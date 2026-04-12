use crate::core::models::{DocumentType, FetchOptions, Patent, normalize_patent_number};
use crate::core::{BrowserManager, CdpPage};
use crate::core::{Error, Result};
use async_trait::async_trait;

#[async_trait]
pub trait PatentSearch: Send + Sync {
    async fn fetch(&self, options: &FetchOptions) -> Result<Patent>;
}

pub struct PatentSearcher {
    browser_manager: BrowserManager,
    verbose: bool,
}

#[async_trait]
impl PatentSearch for PatentSearcher {
    async fn fetch(&self, options: &FetchOptions) -> Result<Patent> {
        self.fetch_internal(options).await
    }
}

impl PatentSearcher {
    pub async fn new(
        browser_path: Option<std::path::PathBuf>,
        headless: bool,
        debug: bool,
        verbose: bool,
        chrome_args: Vec<String>,
    ) -> Result<Self> {
        let browser_manager = BrowserManager::new(browser_path, headless, debug, chrome_args);

        Ok(Self { browser_manager, verbose })
    }

    async fn fetch_internal(&self, options: &FetchOptions) -> Result<Patent> {
        let browser = self.browser_manager.get_browser().await?;
        let page_ws_url = browser.new_page().await?;
        let page = CdpPage::new(&page_ws_url, std::time::Duration::from_secs(30)).await?;

        // Step 1: Navigate to J-PlatPat search page (p0000)
        let search_url = "https://www.j-platpat.inpit.go.jp/p0000";
        if self.verbose {
            eprintln!("Navigating to J-PlatPat: {}", search_url);
        }
        page.goto(search_url).await?;

        // Step 2: Wait for the Angular SPA to fully load
        if self.verbose {
            eprintln!("Waiting for J-PlatPat SPA to load...");
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;

        // Step 3: Enter patent number and click search
        if self.verbose {
            eprintln!("Entering patent number: {}", options.patent_number);
        }

        // Normalize the patent number (convert Google Patents / DOCDB format to J-PlatPat format)
        let normalized = normalize_patent_number(&options.patent_number);
        if self.verbose {
            eprintln!("Normalized: {} (doc_type: {:?})", normalized.number, normalized.doc_type);
        }

        // Determine which input field to use based on document type
        let input_id = match &normalized.doc_type {
            DocumentType::ApplicationNumber => "p00_srchCondtn_txtDocNoInputNo0",
            DocumentType::PublicationNumber => "p00_srchCondtn_txtDocNoInputNo1",
            DocumentType::OppositionNumber => "p00_srchCondtn_txtDocNoInputNo2",
            DocumentType::PatentNumber => "p00_srchCondtn_txtDocNoInputNo3",
        };

        let search_script = format!(
            r#"(async () => {{
                try {{
                    let input = document.getElementById('{}');
                    if (!input) {{
                        return {{ error: "Could not find search input field: {}" }};
                    }}

                    input.focus();
                    input.value = '';

                    input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    input.dispatchEvent(new Event('change', {{ bubbles: true }}));

                    // Use native input value setter to bypass Angular
                    let nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                    nativeInputValueSetter.call(input, '{}');
                    input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    input.dispatchEvent(new Event('change', {{ bubbles: true }}));

                    // Click search button (id: p00_searchBtn_btnDocInquiry)
                    let button = document.getElementById('p00_searchBtn_btnDocInquiry');
                    if (!button) {{
                        return {{ error: "Could not find search button" }};
                    }}

                    button.click();
                    return {{ success: true }};
                }} catch(e) {{
                    return {{ error: e.message }};
                }}
            }})()"#,
            input_id,
            input_id,
            normalized.number.replace('\'', "\\'")
        );

        let search_result = page.evaluate(&search_script).await?;

        if let Some(err) = search_result.get("error") {
            let _ = page.close().await;
            return Err(Error::Fetch(format!("Failed to interact with search form: {}", err)));
        }

        if self.verbose {
            eprintln!("Search submitted, waiting for results...");
        }

        // Step 4: Wait for search results
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;

        // Step 5: Check for confirmation dialog (e.g., "見つかりませんでした")
        // and handle it by clicking "はい" (Yes)
        if self.verbose {
            eprintln!("Checking for confirmation dialog...");
        }

        let handle_dialog_script = r#"(async () => {
            try {
                const body = document.body.innerText;
                // Check if there's a "not found" dialog
                if (body.includes('見つかりませんでした') || body.includes('見つかりません')) {
                    // Find and click "はい" (Yes) button to search anyway
                    const buttons = document.querySelectorAll('a, button');
                    for (let btn of buttons) {
                        if (btn.textContent.trim() === 'はい') {
                            btn.click();
                            // Wait for re-search
                            await new Promise(r => setTimeout(r, 5000));
                            return { handled: true, message: 'Clicked Yes on confirmation' };
                        }
                    }
                    return { handled: false, message: 'Confirmation dialog found but no Yes button' };
                }
                return { handled: false, message: 'No confirmation dialog' };
            } catch(e) {
                return { error: e.message };
            }
        })()"#;

        let dialog_result = page.evaluate(handle_dialog_script).await?;
        if let Some(msg) = dialog_result.get("message")
            && self.verbose
        {
            eprintln!("Dialog: {}", msg);
        }

        // Step 6: Check if results appeared (look for 検索結果一覧)
        let check_results_script = r#"(async () => {
            try {
                const body = document.body.innerText;
                if (body.includes('検索結果一覧')) {
                    return { found: true };
                }
                if (body.includes('該当するデータが見つかりません') || body.includes('見つかりませんでした')) {
                    return { found: false, noResults: true };
                }
                return { found: false, noResults: false, preview: body.substring(0, 300) };
            } catch(e) {
                return { error: e.message };
            }
        })()"#;

        let results_check = page.evaluate(check_results_script).await?;
        let no_results = results_check.get("noResults").and_then(|v| v.as_bool()).unwrap_or(false);
        let found = results_check.get("found").and_then(|v| v.as_bool()).unwrap_or(false);

        if no_results {
            let _ = page.close().await;
            return Err(Error::Fetch(format!(
                "No results found for patent number: {}",
                options.patent_number
            )));
        }

        if !found {
            let preview = results_check.get("preview").and_then(|v| v.as_str()).unwrap_or("N/A");
            let _ = page.close().await;
            return Err(Error::Fetch(format!(
                "Search results not found. Page preview: {}",
                preview
            )));
        }

        if self.verbose {
            eprintln!("Search results found, clicking result link...");
        }

        // Step 7: Click the result link — J-PlatPat opens the detail page in a new tab
        let click_script = format!(
            r#"(async () => {{
                try {{
                    const searchNum = '{}';
                    const searchNumNoHyphen = searchNum.replace(/-/g, '');
                    const links = document.querySelectorAll('a');

                    let targetLink = null;
                    for (let link of links) {{
                        const text = link.textContent.trim();
                        if ((text.includes(searchNum) || text.includes(searchNumNoHyphen)) && text.length < 50) {{
                            targetLink = link;
                            break;
                        }}
                    }}

                    if (!targetLink) {{
                        for (let link of links) {{
                            const text = link.textContent.trim();
                            if (text.match(/^(特許第?\d|特開\d|特願\d|実願\d|実開\d)/) && text.length < 50) {{
                                targetLink = link;
                                break;
                            }}
                        }}
                    }}

                    if (!targetLink) {{
                        return {{ error: "Could not find result link" }};
                    }}

                    targetLink.click();
                    return {{ success: true, clickedText: targetLink.textContent.trim() }};
                }} catch(e) {{
                    return {{ error: e.message }};
                }}
            }})()"#,
            normalized.number.replace('\'', "\\'")
        );

        let click_result = page.evaluate(&click_script).await?;

        if let Some(err) = click_result.get("error") {
            let _ = page.close().await;
            return Err(Error::Fetch(format!("Failed to click search result: {}", err)));
        }

        let clicked_text =
            click_result.get("clickedText").and_then(|v| v.as_str()).unwrap_or("unknown");
        if self.verbose {
            eprintln!("Clicked result link: {}", clicked_text);
        }

        // Wait for the new tab to open and load
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;

        // Find the new tab via CDP HTTP API and connect to it
        let targets_after = browser.list_targets().await?;
        let page_id = page_ws_url.rsplit('/').next().unwrap_or("");

        // Find a tab whose URL contains j-platpat detail page (p0200/p0300)
        let mut detail_ws_url = None;

        for target in &targets_after {
            let id = target.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let ws = target.get("webSocketDebuggerUrl").and_then(|v| v.as_str()).unwrap_or("");
            let target_type = target.get("type").and_then(|v| v.as_str()).unwrap_or("");

            if self.verbose {
                eprintln!(
                    "Target: type={} id={} url={}",
                    target_type,
                    id,
                    &url[..url.len().min(80)]
                );
            }

            if target_type == "page"
                && id != page_id
                && url.contains("j-platpat.inpit.go.jp")
                && (url.contains("p0200") || url.contains("p0300") || !url.contains("p0000"))
            {
                if self.verbose {
                    eprintln!("Found detail tab: {} -> {}", id, url);
                }
                detail_ws_url = Some(ws.to_string());
                break;
            }
        }

        // If we didn't find a tab with a loaded detail page, try any new non-p0000 page
        if detail_ws_url.is_none() {
            for target in &targets_after {
                let id = target.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let url = target.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let ws = target.get("webSocketDebuggerUrl").and_then(|v| v.as_str()).unwrap_or("");
                let target_type = target.get("type").and_then(|v| v.as_str()).unwrap_or("");

                if target_type == "page" && id != page_id && !url.starts_with("chrome://") {
                    if self.verbose {
                        eprintln!("Found potential detail tab: {} -> {}", id, url);
                    }
                    detail_ws_url = Some(ws.to_string());
                    break;
                }
            }
        }

        let detail_ws = match detail_ws_url {
            Some(ws) => ws,
            None => {
                let _ = page.close().await;
                return Err(Error::Fetch(format!(
                    "No new tab opened after clicking '{}'. J-PlatPat may have blocked popup.",
                    clicked_text
                )));
            }
        };

        // Connect to the detail page tab
        if self.verbose {
            eprintln!("Connecting to detail page tab...");
        }
        let detail_page = CdpPage::new(&detail_ws, std::time::Duration::from_secs(30)).await?;

        // Wait for the detail page to fully load
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;

        // Verify we're on the detail page
        let check_detail_script = r#"(async () => {
            try {
                const text = document.body.innerText;
                if (text.includes('【発明の名称】') || text.includes('【特許番号】')) {
                    return { onDetailPage: true };
                }
                return { onDetailPage: false, url: window.location.href, preview: text.substring(0, 500) };
            } catch(e) {
                return { error: e.message };
            }
        })()"#;

        let detail_check = detail_page.evaluate(check_detail_script).await?;
        let on_detail = detail_check.get("onDetailPage").and_then(|v| v.as_bool()).unwrap_or(false);

        if !on_detail {
            let preview = detail_check.get("preview").and_then(|v| v.as_str()).unwrap_or("N/A");
            let url = detail_check.get("url").and_then(|v| v.as_str()).unwrap_or("N/A");
            let _ = detail_page.close().await;
            let _ = page.close().await;
            return Err(Error::Fetch(format!(
                "Detail page did not load properly. URL: {}, Preview: {}",
                url, preview
            )));
        }

        // Step 8: Extract patent data from the detail page
        if self.verbose {
            eprintln!("Extracting patent data from detail page...");
        }

        let extract_script = include_str!("scripts/extract_patent.js");
        let result = detail_page.evaluate(extract_script).await?;

        if let Some(err) = result.get("error") {
            let url = result.get("url").and_then(|v| v.as_str()).unwrap_or("N/A");
            let preview = result.get("preview").and_then(|v| v.as_str()).unwrap_or("N/A");
            let _ = detail_page.close().await;
            let _ = page.close().await;
            return Err(Error::Fetch(format!(
                "Failed to extract patent data: {} | URL: {} | Preview: {}",
                err, url, preview
            )));
        }

        let patent = parse_patent_result(result, &options.patent_number)?;

        let _ = detail_page.close().await;
        let _ = page.close().await;

        Ok(patent)
    }
}

fn parse_patent_result(result: serde_json::Value, patent_number: &str) -> Result<Patent> {
    let title = result["title"].as_str().unwrap_or("No Title").to_string();
    let abstract_text = result["abstract"].as_str().map(String::from);

    // Parse description paragraphs
    let description_paragraphs = result["description_paragraphs"].as_array().and_then(|paras| {
        let parsed: Vec<crate::core::models::DescriptionParagraph> = paras
            .iter()
            .filter_map(|p| {
                Some(crate::core::models::DescriptionParagraph {
                    number: p["number"].as_str()?.to_string(),
                    text: p["text"].as_str()?.to_string(),
                })
            })
            .collect();
        if parsed.is_empty() { None } else { Some(parsed) }
    });

    // Parse claims
    let claims = result["claims"].as_array().and_then(|claims_arr| {
        let parsed: Vec<crate::core::models::Claim> = claims_arr
            .iter()
            .filter_map(|c| {
                Some(crate::core::models::Claim {
                    number: c["number"].as_str()?.to_string(),
                    text: c["text"].as_str()?.to_string(),
                })
            })
            .collect();
        if parsed.is_empty() { None } else { Some(parsed) }
    });

    // Parse applicants
    let applicants: Option<Vec<crate::core::models::Applicant>> =
        result["applicants"].as_array().and_then(|arr| {
            let parsed: Vec<crate::core::models::Applicant> = arr
                .iter()
                .filter_map(|a| {
                    Some(crate::core::models::Applicant {
                        name: a["name"].as_str()?.to_string(),
                        address: a["address"].as_str().map(String::from),
                        country: a["country"].as_str().map(String::from),
                        code: a["code"].as_str().map(String::from),
                    })
                })
                .collect();
            if parsed.is_empty() { None } else { Some(parsed) }
        });

    // Parse inventors
    let inventors: Option<Vec<crate::core::models::Inventor>> =
        result["inventors"].as_array().and_then(|arr| {
            let parsed: Vec<crate::core::models::Inventor> = arr
                .iter()
                .filter_map(|i| {
                    Some(crate::core::models::Inventor { name: i["name"].as_str()?.to_string() })
                })
                .collect();
            if parsed.is_empty() { None } else { Some(parsed) }
        });

    // Parse IPC classifications
    let ipc_classifications: Option<Vec<crate::core::models::IpcClassification>> =
        result["ipc_classifications"].as_array().and_then(|arr| {
            let parsed: Vec<crate::core::models::IpcClassification> = arr
                .iter()
                .filter_map(|c| {
                    Some(crate::core::models::IpcClassification {
                        section: c["section"].as_str()?.to_string(),
                        class: c["class"].as_str()?.to_string(),
                        subclass: c["subclass"].as_str()?.to_string(),
                        group: c["group"].as_str().map(String::from),
                        subgroup: c["subgroup"].as_str().map(String::from),
                        symbol: c["symbol"].as_str()?.to_string(),
                        description: c["description"].as_str().map(String::from),
                    })
                })
                .collect();
            if parsed.is_empty() { None } else { Some(parsed) }
        });

    // Parse F-terms
    let f_terms: Option<Vec<String>> = result["f_terms"].as_array().and_then(|arr| {
        let parsed: Vec<String> = arr.iter().filter_map(|f| f.as_str().map(String::from)).collect();
        if parsed.is_empty() { None } else { Some(parsed) }
    });

    let application_number = result["application_number"].as_str().map(String::from);
    let filing_date = result["filing_date"].as_str().map(String::from);
    let publication_date = result["publication_date"].as_str().map(String::from);
    let registration_date = result["registration_date"].as_str().map(String::from);
    let patent_num = result["patent_number"].as_str().map(String::from);
    let legal_status = result["legal_status"].as_str().map(String::from);

    let id = result["id"].as_str().map(String::from).unwrap_or_else(|| patent_number.to_string());
    let url = result["url"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| "https://www.j-platpat.inpit.go.jp/".to_string());

    Ok(Patent {
        id,
        title,
        abstract_text,
        description_paragraphs,
        claims,
        images: None,
        application_number,
        filing_date,
        publication_date,
        registration_date,
        patent_number: patent_num,
        applicants,
        inventors,
        ipc_classifications,
        f_terms,
        priority_documents: None,
        family_applications: None,
        legal_status,
        url,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_patent_result() {
        let result = json!({
            "title": "遊技機",
            "id": "特許7000001",
            "patent_number": "特許第7000001号",
            "application_number": "特願2020-10014",
            "filing_date": "2020.1.24",
            "publication_number": "特開2020-58934",
            "publication_date": "2020.4.16",
            "registration_date": "2021.12.27",
            "legal_status": "特許 有効 (年金の支払い)",
            "applicants": [
                {"name": "株式会社大一商会", "code": "000148922"}
            ],
            "inventors": [
                {"name": "市原 高明"},
                {"name": "坂根 渉"}
            ],
            "ipc_classifications": [
                {"section": "A", "class": "63", "subclass": "F", "symbol": "A63F 7/02", "group": "7", "subgroup": "02"}
            ],
            "f_terms": ["A63F 7/02 334", "A63F 7/02 333Z"],
            "claims": [
                {"number": "1", "text": "遊技球が流下可能な遊技領域が形成された遊技盤を備え..."}
            ],
            "description_paragraphs": [
                {"number": "0001", "text": "本発明は、遊技機に関するものである。"}
            ]
        });

        let patent = parse_patent_result(result, "7000001").unwrap();
        assert_eq!(patent.id, "特許7000001");
        assert_eq!(patent.title, "遊技機");
        assert_eq!(patent.patent_number.as_deref(), Some("特許第7000001号"));
        assert_eq!(patent.application_number.as_deref(), Some("特願2020-10014"));
        assert_eq!(patent.filing_date.as_deref(), Some("2020.1.24"));

        let applicants = patent.applicants.as_ref().unwrap();
        assert_eq!(applicants.len(), 1);
        assert_eq!(applicants[0].name, "株式会社大一商会");

        let inventors = patent.inventors.as_ref().unwrap();
        assert_eq!(inventors.len(), 2);
        assert_eq!(inventors[0].name, "市原 高明");

        let ipc = patent.ipc_classifications.as_ref().unwrap();
        assert_eq!(ipc.len(), 1);
        assert_eq!(ipc[0].symbol, "A63F 7/02");

        let claims = patent.claims.as_ref().unwrap();
        assert_eq!(claims.len(), 1);
        assert!(claims[0].text.starts_with("遊技球が流下可能な"));
    }
}
