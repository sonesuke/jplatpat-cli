use crate::core::config::Config;
use crate::core::models::FetchOptions;
use crate::core::models::Patent;
use crate::core::patent_search::{PatentSearch, PatentSearcher};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    handler::server::{tool::ToolRouter, wrapper::Parameters},
    model::{
        ErrorCode, Implementation, ProtocolVersion, ServerCapabilities, ServerInfo, ToolsCapability,
    },
    schemars::{self, JsonSchema, schema_for},
    service::{NotificationContext, RequestContext},
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use tokio::io::{stdin, stdout};
use tokio::sync::RwLock;

pub mod cypher;

use cypher_rs::CypherEngine;

/// Request parameters for fetching a patent
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, Hash, PartialEq, Eq)]
pub struct FetchPatentRequest {
    #[schemars(description = "The patent number (e.g., '7000001', '2024-123456')")]
    pub patent_id: String,
}

/// Fetch result summary for returning to AI
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FetchResultSummary {
    #[schemars(description = "Path to the output JSON file")]
    pub output_file: String,

    #[schemars(description = "JSON schema of the patent data")]
    pub schema: Value,

    #[schemars(description = "Graph schema for Cypher queries")]
    pub graph_schema: Option<String>,

    #[schemars(description = "Dataset name for Cypher queries")]
    pub dataset: Option<String>,
}

/// MCP handler for J-PlatPat CLI
#[derive(Clone)]
pub struct PatentHandler {
    tool_router: ToolRouter<PatentHandler>,
    searcher: Arc<dyn PatentSearch>,
    // Cypher store for auto-loading fetch results
    cypher_store: Arc<RwLock<HashMap<String, CypherEngine>>>,
}

#[tool_router(router = tool_router)]
impl PatentHandler {
    pub fn new(searcher: Arc<dyn PatentSearch>) -> Self {
        Self {
            tool_router: Self::tool_router(),
            searcher,
            cypher_store: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Generate deterministic dataset name from fetch request
    fn dataset_name_from_fetch(patent_id: &str) -> String {
        let mut hasher = DefaultHasher::new();
        patent_id.hash(&mut hasher);
        let hash = hasher.finish();
        format!("fetch-{:x}", hash)
    }

    /// Evict old datasets if exceeding max cache size
    async fn evict_old_datasets(&self) {
        const MAX_CACHE_SIZE: usize = 100;
        let mut store = self.cypher_store.write().await;
        while store.len() > MAX_CACHE_SIZE {
            if let Some(key) = store.keys().next().cloned() {
                store.remove(&key);
            }
        }
    }

    /// Load JSON data into Cypher store and return graph schema
    async fn load_to_cypher(
        &self,
        name: String,
        json: &Value,
        root_label: Option<&str>,
    ) -> Option<String> {
        let engine_result = if let Some(label) = root_label {
            CypherEngine::from_json_with_label(json, label)
        } else {
            CypherEngine::from_json_auto(json)
        };

        let engine = match engine_result {
            Ok(e) => e,
            Err(_) => {
                let fallback_json = if let Some(label) = root_label {
                    json!({ label: [{"id": "_dummy", "_label": label }] })
                } else {
                    json!({ "Patent": [{"id": "_dummy", "title": "", "url": "" }] })
                };
                CypherEngine::from_json_auto(&fallback_json).ok()?
            }
        };

        let graph_schema = engine.get_schema();

        let mut store = self.cypher_store.write().await;
        store.insert(name.clone(), engine);

        Some(graph_schema)
    }

    /// Fetch details of a specific patent by ID from J-PlatPat
    #[tool(description = "Fetch details of a specific patent by ID from J-PlatPat")]
    pub async fn fetch_patent(
        &self,
        Parameters(request): Parameters<FetchPatentRequest>,
    ) -> Result<String, ErrorData> {
        let options = FetchOptions { patent_number: request.patent_id.clone(), language: None };

        let patent = self.searcher.fetch(&options).await.map_err(|e| {
            ErrorData::new(ErrorCode::INTERNAL_ERROR, format!("Fetch failed: {}", e), None)
        })?;

        // Generate JSON schema for Patent
        let schema = schema_for!(Patent);

        // Create temp file and write results
        let temp_dir = std::env::temp_dir();
        let file_name = format!("patent-{}.json", uuid::Uuid::new_v4());
        let output_path = temp_dir.join(&file_name);
        let json_str = serde_json::to_string_pretty(&patent).unwrap_or_default();

        tokio::fs::write(&output_path, &json_str).await.map_err(|e| {
            ErrorData::new(
                ErrorCode::INTERNAL_ERROR,
                format!("Failed to write to file {}: {}", output_path.display(), e),
                None,
            )
        })?;

        // Auto-load into Cypher for querying
        let json_value: Value = serde_json::from_str(&json_str).unwrap_or_default();
        let dataset_name = Self::dataset_name_from_fetch(&request.patent_id);
        let graph_schema =
            self.load_to_cypher(dataset_name.clone(), &json_value, Some("Patent")).await;

        // Evict old datasets if exceeding max cache size
        self.evict_old_datasets().await;

        let summary = FetchResultSummary {
            output_file: output_path.to_str().unwrap().to_string(),
            schema: serde_json::to_value(schema).unwrap(),
            graph_schema,
            dataset: Some(dataset_name),
        };
        Ok(serde_json::to_string_pretty(&summary).unwrap_or_default())
    }

    /// Execute Cypher query on loaded patent dataset
    #[tool(description = "Execute a Cypher query on a loaded patent dataset")]
    pub async fn execute_cypher(
        &self,
        Parameters(request): Parameters<cypher::ExecuteCypherRequest>,
    ) -> Result<String, ErrorData> {
        let store = self.cypher_store.read().await;
        let engine = store.get(&request.dataset).ok_or_else(|| {
            ErrorData::new(
                ErrorCode::INVALID_PARAMS,
                format!("Dataset '{}' not found. Run fetch_patent first.", request.dataset),
                None,
            )
        })?;

        let result = engine.execute(&request.query).map_err(|e| {
            ErrorData::new(
                ErrorCode::INTERNAL_ERROR,
                format!("Query execution failed: {}", e),
                None,
            )
        })?;

        let results = result.as_json_array();
        let row_count = results.as_array().map(|a| a.len()).unwrap_or(0);

        let response = cypher::ExecuteCypherResponse { results, row_count };

        Ok(serde_json::to_string_pretty(&response).unwrap_or_default())
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for PatentHandler {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities {
                tools: Some(ToolsCapability { list_changed: Some(false) }),
                ..Default::default()
            },
            instructions: Some(
                "J-PlatPat CLI MCP Server - Fetch patents from J-PlatPat (Japan Patent Office)"
                    .to_string(),
            ),
            server_info: Implementation {
                name: "jplatpat-cli".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                ..Default::default()
            },
        }
    }

    async fn ping(&self, _ctx: RequestContext<RoleServer>) -> Result<(), ErrorData> {
        Ok(())
    }

    async fn on_initialized(&self, _ctx: NotificationContext<RoleServer>) {
        // Client initialized
    }
}

/// Run the MCP server over stdio
pub async fn run() -> anyhow::Result<()> {
    let config = Config::load()?;
    let (browser_path, chrome_args) = config.resolve();
    let searcher = PatentSearcher::new(browser_path, true, false, false, chrome_args)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to create PatentSearcher: {}", e))?;
    let handler = PatentHandler::new(Arc::new(searcher));

    let server = handler
        .serve((stdin(), stdout()))
        .await
        .map_err(|e| anyhow::anyhow!("Failed to serve MCP server: {}", e))?;

    server.waiting().await.map_err(|e| anyhow::anyhow!("MCP server error: {}", e))?;

    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::core::models::Claim;
    use crate::core::models::Patent;

    struct MockSearcher;

    #[async_trait::async_trait]
    impl PatentSearch for MockSearcher {
        async fn fetch(&self, options: &FetchOptions) -> crate::core::Result<Patent> {
            if options.patent_number == "FAIL" {
                return Err(crate::core::Error::Other("Mock failure".to_string()));
            }
            return Ok(Patent {
                id: options.patent_number.clone(),
                title: "Mock Patent".to_string(),
                ..Default::default()
            });
        }
    }

    #[tokio::test]
    async fn test_fetch_patent() {
        let handler = PatentHandler::new(Arc::new(MockSearcher));

        // Success case
        let request = FetchPatentRequest { patent_id: "7000001".to_string() };
        let result = handler.fetch_patent(Parameters(request)).await;
        assert!(result.is_ok());
        let result_str = result.unwrap();

        assert!(result_str.contains("\"output_file\""));
        assert!(result_str.contains("\"schema\""));

        let summary: FetchResultSummary = serde_json::from_str(&result_str).unwrap();
        assert!(summary.output_file.starts_with('/'));
        assert!(summary.schema.is_object());

        // Clean up
        let _ = tokio::fs::remove_file(&summary.output_file).await;

        // Error case
        let request = FetchPatentRequest { patent_id: "FAIL".to_string() };
        let result = handler.fetch_patent(Parameters(request)).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.message.contains("Fetch failed"));
    }

    #[tokio::test]
    async fn test_claims_via_cypher_relationship() {
        let patent_with_claims = Patent {
            id: "JP123".to_string(),
            title: "Test Patent".to_string(),
            abstract_text: Some("Test abstract".to_string()),
            claims: Some(vec![
                Claim { number: "1".to_string(), text: "A method for doing X.".to_string() },
                Claim {
                    number: "2".to_string(),
                    text: "The method of claim 1, further comprising Y.".to_string(),
                },
            ]),
            ..Default::default()
        };

        let json_value = serde_json::to_value(&patent_with_claims).unwrap();
        let engine = CypherEngine::from_json_with_label(&json_value, "Patent").unwrap();

        let result = engine.execute("MATCH (c:claims) RETURN c.text").unwrap();
        let json = result.as_json_array();
        let arr = json.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["c.text"], "A method for doing X.");
    }
}
