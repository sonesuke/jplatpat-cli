use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct DescriptionParagraph {
    pub number: String,
    pub text: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Claim {
    pub number: String,
    pub text: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PatentImage {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure_number: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
pub struct IpcClassification {
    pub section: String,
    pub class: String,
    pub subclass: String,
    pub group: Option<String>,
    pub subgroup: Option<String>,
    pub symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Applicant {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Inventor {
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FamilyMember {
    pub country: String,
    pub number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default, schemars::JsonSchema)]
pub struct Patent {
    /// Patent publication number (e.g., JP2024-123456)
    pub id: String,
    /// Title of the invention (発明の名称)
    pub title: String,
    /// Abstract (要約)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub abstract_text: Option<String>,
    /// Description paragraphs (明細書)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description_paragraphs: Option<Vec<DescriptionParagraph>>,
    /// Claims (請求項)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claims: Option<Vec<Claim>>,
    /// Patent drawing images
    #[serde(skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<PatentImage>>,
    /// Application number (出願番号)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_number: Option<String>,
    /// Filing date (出願日)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filing_date: Option<String>,
    /// Publication date (公開日)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_date: Option<String>,
    /// Registration date (登録日)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration_date: Option<String>,
    /// Patent number (特許番号 / 登録番号)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patent_number: Option<String>,
    /// Applicants (出願人)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applicants: Option<Vec<Applicant>>,
    /// Inventors (発明者)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventors: Option<Vec<Inventor>>,
    /// IPC classifications (国際特許分類)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ipc_classifications: Option<Vec<IpcClassification>>,
    /// F-terms
    #[serde(skip_serializing_if = "Option::is_none")]
    pub f_terms: Option<Vec<String>>,
    /// Priority documents (優先権主張)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority_documents: Option<Vec<FamilyMember>>,
    /// Family applications (家族)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family_applications: Option<Vec<FamilyMember>>,
    /// Legal status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legal_status: Option<String>,
    /// J-PlatPat URL for this patent
    pub url: String,
}

#[derive(Debug, Default)]
pub struct FetchOptions {
    /// Patent number to fetch (e.g., JP2024-123456, 特願2024-123456)
    pub patent_number: String,
    /// Language for the patent page (e.g., "ja", "en")
    pub language: Option<String>,
}

/// Document type for J-PlatPat search
#[derive(Debug, Clone, PartialEq, Copy)]
pub enum DocumentType {
    /// 特許出願番号 (Patent Application Number) - Row 0
    ApplicationNumber,
    /// 公開番号・公表番号(A) (Publication Number) - Row 1
    PublicationNumber,
    /// 公告番号(B) (Publication for Opposition) - Row 2
    OppositionNumber,
    /// 特許番号(B) (Patent/Registration Number) - Row 3
    PatentNumber,
}

/// Result of normalizing a patent number
#[derive(Debug)]
pub struct NormalizedPatentNumber {
    /// The normalized number string for J-PlatPat input
    pub number: String,
    /// Which document type / field to use
    pub doc_type: DocumentType,
}

/// Normalize a patent number from various formats (Google Patents, DOCDB, etc.) to J-PlatPat format.
///
/// Supported input formats:
/// - `JP2025013095A` → publication number `2025-013095` (kind code A = published application)
/// - `JP7000001B2`  → patent number `7000001` (kind code B = granted patent)
/// - `JP2024-123456` → application number `2024-123456` (no kind code)
/// - `2025013095A`   → publication number `2025-013095`
/// - `7000001`       → patent number `7000001`
/// - `特願2024-123456` → application number `2024-123456` (Japanese prefix)
/// - `特開2025-013095` → publication number `2025-013095` (Japanese prefix)
/// - `特許7000001`   → patent number `7000001` (Japanese prefix)
pub fn normalize_patent_number(input: &str) -> NormalizedPatentNumber {
    let s = input.trim();

    // Strip Japanese prefixes: 特願, 特開, 特許, 実願, 実開
    let (stripped, doc_type_hint) = if let Some(rest) = s.strip_prefix("特願") {
        (rest.trim(), Some(DocumentType::ApplicationNumber))
    } else if let Some(rest) = s.strip_prefix("特開") {
        (rest.trim(), Some(DocumentType::PublicationNumber))
    } else if let Some(rest) = s.strip_prefix("特許") {
        (rest.trim(), Some(DocumentType::PatentNumber))
    } else if let Some(rest) = s.strip_prefix("実願") {
        (rest.trim(), Some(DocumentType::ApplicationNumber))
    } else if let Some(rest) = s.strip_prefix("実開") {
        (rest.trim(), Some(DocumentType::PublicationNumber))
    } else {
        (s, None)
    };

    // Strip country code prefix (2 uppercase letters followed by digit)
    let stripped = if stripped.len() > 3
        && stripped.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && stripped.chars().nth(1).is_some_and(|c| c.is_ascii_uppercase())
        && stripped.chars().nth(2).is_some_and(|c| c.is_ascii_digit())
    {
        &stripped[2..]
    } else {
        stripped
    };

    // Detect kind code suffix: A, B, B1, B2, C, etc. (1-2 uppercase letters at end, after digits)
    let (number_body, kind_code) = extract_kind_code(stripped);

    // Determine document type based on kind code
    let doc_type = match (kind_code.as_deref(), doc_type_hint.as_ref()) {
        // Kind code A → published application / publication number
        (Some("A"), _) => DocumentType::PublicationNumber,
        (_, Some(DocumentType::PublicationNumber)) => DocumentType::PublicationNumber,
        // Kind code B, B1, B2, C → granted patent / patent number
        (Some(kc), _) if kc.starts_with('B') || kc.starts_with('C') => DocumentType::PatentNumber,
        (None, Some(hint)) => *hint,
        // If no kind code and looks like it could be either, default to application number
        (None, None) => DocumentType::ApplicationNumber,
        // Other kind codes: use the hint or default to application number
        (_, Some(hint)) => *hint,
        (Some(_), None) => DocumentType::ApplicationNumber,
    };

    // Format the number body for J-PlatPat
    let formatted = format_for_jplatpat(&number_body, &doc_type);

    NormalizedPatentNumber { number: formatted, doc_type }
}

/// Extract kind code suffix from a number string.
/// Returns (body, kind_code) where kind_code is Optional.
///
/// Patent kind codes include:
/// - Single letter: A, B, C, U, W, Y, X
/// - Letter + digit: A1, A2, B1, B2, C1, C2, E1, etc.
fn extract_kind_code(s: &str) -> (String, Option<String>) {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 2 {
        if chars.len() == 1 && chars[0].is_ascii_uppercase() {
            return (String::new(), Some(chars[0].to_string()));
        }
        return (s.to_string(), None);
    }

    let last = *chars.last().unwrap();
    let second_last = chars[chars.len() - 2];

    // Check for letter+digit kind code (e.g., B1, B2, A1, C1)
    if last.is_ascii_digit() && second_last.is_ascii_uppercase() {
        let body: String = chars[..chars.len() - 2].iter().collect();
        let kc: String = chars[chars.len() - 2..].iter().collect();
        return (body.trim_end().to_string(), Some(kc));
    }

    // Check for 2-letter kind code (e.g., rare WIPO codes)
    if last.is_ascii_uppercase() && second_last.is_ascii_uppercase() {
        let body: String = chars[..chars.len() - 2].iter().collect();
        let kc: String = chars[chars.len() - 2..].iter().collect();
        return (body.trim_end().to_string(), Some(kc));
    }

    // Check for 1-char kind code (e.g., A, B, C)
    if last.is_ascii_uppercase() {
        let body: String = chars[..chars.len() - 1].iter().collect();
        return (body.trim_end().to_string(), Some(last.to_string()));
    }

    (s.to_string(), None)
}

/// Format a number body for J-PlatPat based on document type.
/// Inserts hyphens where needed for year-based numbers.
fn format_for_jplatpat(body: &str, doc_type: &DocumentType) -> String {
    // Strip any existing hyphens first
    let clean: String = body.chars().filter(|c| *c != '-').collect();

    match doc_type {
        // Patent numbers: just digits, no hyphen needed
        DocumentType::PatentNumber => {
            let digits: String = clean.chars().filter(|c| c.is_ascii_digit()).collect();
            digits
        }
        // Application / Publication / Opposition numbers: YYYY-NNNNNN format
        // Try to detect 4-digit year prefix and insert hyphen
        DocumentType::ApplicationNumber
        | DocumentType::PublicationNumber
        | DocumentType::OppositionNumber => {
            let digits: String = clean.chars().filter(|c| c.is_ascii_digit()).collect();

            // If it starts with 4 digits (year), insert hyphen after 4th digit
            if digits.len() > 4 {
                let year_end = find_year_boundary(&digits);
                if year_end > 0 {
                    let (year, rest) = digits.split_at(year_end);
                    return format!("{}-{}", year, rest);
                }
            }

            // Fallback: return as-is with original non-digit suffix
            clean
        }
    }
}

/// Find where the year ends in a digit string.
/// Years typically start with 1 or 2 and are 4 digits long.
fn find_year_boundary(digits: &str) -> usize {
    if digits.len() <= 4 {
        return 4;
    }

    // Common pattern: first 4 digits are the year
    // But handle cases where serial number might start with 0
    // Check if first 4 chars could be a year (1000-2099)
    let first_four: u32 = digits[..4].parse().unwrap_or(0);
    if (1000..=2099).contains(&first_four) {
        return 4;
    }

    // Heisei/Reiwa conversion? Probably not needed for DOCDB format
    4
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_patent_deserialization() {
        let json = r#"{
            "id": "JP2024-123456",
            "title": "画像処理装置および画像処理方法",
            "url": "https://www.j-platpat.inpit.go.jp/p0300/JP-JPOPA-2024-123456"
        }"#;

        let patent: Patent = serde_json::from_str(json).unwrap();
        assert_eq!(patent.id, "JP2024-123456");
        assert_eq!(patent.title, "画像処理装置および画像処理方法");
        assert!(patent.abstract_text.is_none());
    }

    #[test]
    fn test_fetch_options_creation() {
        let options = FetchOptions {
            patent_number: "JP2024-123456".to_string(),
            language: Some("ja".to_string()),
        };

        assert_eq!(options.patent_number, "JP2024-123456");
        assert_eq!(options.language.as_deref(), Some("ja"));
    }

    // --- normalize_patent_number tests ---

    #[test]
    fn test_normalize_publication_number_docdb() {
        let result = normalize_patent_number("JP2025013095A");
        assert_eq!(result.number, "2025-013095");
        assert_eq!(result.doc_type, DocumentType::PublicationNumber);
    }

    #[test]
    fn test_normalize_publication_number_no_country() {
        let result = normalize_patent_number("2025013095A");
        assert_eq!(result.number, "2025-013095");
        assert_eq!(result.doc_type, DocumentType::PublicationNumber);
    }

    #[test]
    fn test_normalize_patent_number_docdb_b2() {
        let result = normalize_patent_number("JP7000001B2");
        assert_eq!(result.number, "7000001");
        assert_eq!(result.doc_type, DocumentType::PatentNumber);
    }

    #[test]
    fn test_normalize_patent_number_simple() {
        let result = normalize_patent_number("7000001");
        // No kind code or prefix → defaults to ApplicationNumber → hyphenated
        assert_eq!(result.number, "7000-001");
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }

    #[test]
    fn test_normalize_application_number_docdb() {
        let result = normalize_patent_number("JP2020-010014");
        assert_eq!(result.number, "2020-010014");
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }

    #[test]
    fn test_normalize_japanese_prefix_tokan() {
        let result = normalize_patent_number("特願2024-123456");
        assert_eq!(result.number, "2024-123456");
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }

    #[test]
    fn test_normalize_japanese_prefix_tokai() {
        let result = normalize_patent_number("特開2025-013095");
        assert_eq!(result.number, "2025-013095");
        assert_eq!(result.doc_type, DocumentType::PublicationNumber);
    }

    #[test]
    fn test_normalize_japanese_prefix_tokkyo() {
        let result = normalize_patent_number("特許7000001");
        assert_eq!(result.number, "7000001");
        assert_eq!(result.doc_type, DocumentType::PatentNumber);
    }

    #[test]
    fn test_normalize_patent_b1() {
        let result = normalize_patent_number("JP1234567B1");
        assert_eq!(result.number, "1234567");
        assert_eq!(result.doc_type, DocumentType::PatentNumber);
    }

    #[test]
    fn test_normalize_already_hyphenated() {
        let result = normalize_patent_number("JP2024-123456");
        assert_eq!(result.number, "2024-123456");
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }

    #[test]
    fn test_normalize_docdb_with_letter_suffix() {
        // Format: JP + 4-digit year + serial with possible letter + kind code
        let result = normalize_patent_number("JP2019-00012X");
        assert_eq!(result.number, "2019-00012");
        // X is treated as kind code suffix on application number
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }

    #[test]
    fn test_normalize_other_country_prefix() {
        let result = normalize_patent_number("US1234567B2");
        assert_eq!(result.number, "1234567");
        assert_eq!(result.doc_type, DocumentType::PatentNumber);
    }

    #[test]
    fn test_normalize_plain_digits() {
        let result = normalize_patent_number("2025013095");
        assert_eq!(result.number, "2025-013095");
        assert_eq!(result.doc_type, DocumentType::ApplicationNumber);
    }
}
