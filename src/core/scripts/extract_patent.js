(() => {
    try {
        // Get the full text content of the patent detail page
        const text = document.body.innerText;

        // Check if we're on the detail page
        if (!text.includes('【発明の名称】') && !text.includes('【特許番号】')) {
            return { error: "Not on a patent detail page", url: window.location.href, preview: text.substring(0, 500) };
        }

        // --- Extract patent number (11) ---
        let patentNumber = '';
        let patentId = '';
        const patentNumMatch = text.match(/\(11\)【特許番号】[^\n]+/);
        if (patentNumMatch) {
            const line = patentNumMatch[0];
            // Extract the formal number e.g., "特許第7000001号"
            const formalMatch = line.match(/特許第\d+号/);
            if (formalMatch) patentNumber = formalMatch[0];
            // Extract the short ID e.g., "P7000001"
            const idMatch = line.match(/\(P?\d+[A-Z]?\)/);
            if (idMatch) patentId = idMatch[0];
            // Fallback: use full match
            if (!patentNumber) patentNumber = line.replace(/\(11\)【特許番号】/, '').trim();
        }

        // --- Extract publication type (12) ---
        let publicationType = '';
        const pubTypeMatch = text.match(/\(12\)【公報種別】[^\n]+/);
        if (pubTypeMatch) {
            publicationType = pubTypeMatch[0].replace(/\(12\)【公報種別】/, '').trim();
        }

        // --- Extract title (54) ---
        let title = '';
        const titleMatch = text.match(/\(54\)【発明の名称】([^\n]+)/);
        if (titleMatch) {
            title = titleMatch[1].trim();
        }

        // --- Extract IPC classifications (51) ---
        let ipcClassifications = [];
        const ipcSection = text.match(/\(51\)【国際特許分類】[\s\S]*?(?=\n【|$)/);
        if (ipcSection) {
            const ipcText = ipcSection[0];
            // Match IPC symbols like A63F 7/02  (2006.01)
            const ipcMatches = ipcText.matchAll(/[Ａ-ＺA-Z]\d{0,2}[Ａ-ＺA-Z]?\s*\d+\/\d+\s*(?:\(\d{4}\.\d{2}\))?/g);
            for (const m of ipcMatches) {
                const symbol = m[0].trim().replace(/\(\d{4}\.\d{2}\)/, '').trim();
                const parts = symbol.match(/([Ａ-ＺA-Z])\s*(\d{0,2})\s*([Ａ-ＺA-Z])\s*(\d+)\/(\d+)/);
                if (parts) {
                    ipcClassifications.push({
                        section: parts[1],
                        class: parts[2],
                        subclass: parts[3],
                        group: parts[4],
                        subgroup: parts[5],
                        symbol: symbol
                    });
                }
            }
        }

        // --- Extract F-terms ---
        let fTerms = [];
        const fiSection = text.match(/【ＦＩ】[\s\S]*?(?=\n【|$)/);
        if (fiSection) {
            const fiText = fiSection[0];
            const fiMatches = fiText.matchAll(/[Ａ-ＺA-Z]\d{0,2}[Ａ-ＺA-Z]?\s*\d+\/\d+\s*[Ａ-ＺA-Z\d]+/g);
            for (const m of fiMatches) {
                fTerms.push(m[0].trim());
            }
        }

        // --- Extract application number (21) ---
        let applicationNumber = '';
        const appNumMatch = text.match(/\(21\)【出願番号】[^\n]+/);
        if (appNumMatch) {
            applicationNumber = appNumMatch[0].replace(/\(21\)【出願番号】/, '').trim();
        }

        // --- Extract filing date (22) ---
        let filingDate = '';
        const filingDateMatch = text.match(/\(22\)【出願日】[^\n]+/);
        if (filingDateMatch) {
            const raw = filingDateMatch[0].replace(/\(22\)【出願日】/, '').trim();
            // Extract western date e.g., 2020.1.24
            const dateMatch = raw.match(/\((\d{4}\.\d{1,2}\.\d{1,2})\)/);
            filingDate = dateMatch ? dateMatch[1] : raw;
        }

        // --- Extract registration date (24) ---
        let registrationDate = '';
        const regDateMatch = text.match(/\(24\)【登録日】[^\n]+/);
        if (regDateMatch) {
            const raw = regDateMatch[0].replace(/\(24\)【登録日】/, '').trim();
            const dateMatch = raw.match(/\((\d{4}\.\d{1,2}\.\d{1,2})\)/);
            registrationDate = dateMatch ? dateMatch[1] : raw;
        }

        // --- Extract publication number (65) and date (43) ---
        let publicationNumber = '';
        const pubNumMatch = text.match(/\(65\)【公開番号】[^\n]+/);
        if (pubNumMatch) {
            publicationNumber = pubNumMatch[0].replace(/\(65\)【公開番号】/, '').trim();
        }

        let publicationDate = '';
        const pubDateMatch = text.match(/\(43\)【公開日】[^\n]+/);
        if (pubDateMatch) {
            const raw = pubDateMatch[0].replace(/\(43\)【公開日】/, '').trim();
            const dateMatch = raw.match(/\((\d{4}\.\d{1,2}\.\d{1,2})\)/);
            publicationDate = dateMatch ? dateMatch[1] : raw;
        }

        // --- Extract legal status from the header area ---
        let legalStatus = '';
        const statusMatch = text.match(/(特許?\s*(?:有効|無効|存続|消滅|取下|却下|放棄)[^\n]*)/);
        if (statusMatch) {
            legalStatus = statusMatch[1].trim();
        }

        // --- Extract applicants/patent holders (73) ---
        let applicants = [];
        // Match (73)【特許権者】 or (73)【出願人】 followed by optional 識別番号 and 氏名又は名称
        const applicantRegex = /\(73\)【(?:特許権者|出願人|出願人・特許権者)】[\s\S]*?(?=\n\(?\d{2}\)?【|$)/g;
        let applicantMatch;
        while ((applicantMatch = applicantRegex.exec(text)) !== null) {
            const block = applicantMatch[0];
            // Extract code (識別番号)
            const codeMatch = block.match(/【識別番号】(\d+)/);
            // Extract name (氏名又は名称)
            const nameMatch = block.match(/【氏名又は名称】(.+)/);
            if (nameMatch) {
                applicants.push({
                    name: nameMatch[1].trim(),
                    code: codeMatch ? codeMatch[1] : null
                });
            }
        }

        // --- Extract inventors (72) ---
        let inventors = [];
        const inventorRegex = /\(72\)【発明者】\s*\n【氏名】([^\n]+)/g;
        let inventorMatch;
        while ((inventorMatch = inventorRegex.exec(text)) !== null) {
            inventors.push({ name: inventorMatch[1].trim() });
        }

        // --- Extract claims (57) 【特許請求の範囲】 ---
        let claims = [];
        const claimsSection = text.match(/\(57\)【特許請求の範囲】[\s\S]*?(?=【発明の詳細な説明】|$)/);
        if (claimsSection) {
            const claimsText = claimsSection[0];
            // Split by 【請求項N】
            const claimParts = claimsText.split(/【請求項\d+】/);
            for (let i = 1; i < claimParts.length; i++) {
                const claimText = claimParts[i].trim();
                if (claimText) {
                    // Extract claim number
                    const numMatch = claimParts[i - 1] || claimsText;
                    // Get the number from the split
                    const numberMatch = claimsText.match(/【請求項(\d+)】/g);
                    if (numberMatch && numberMatch[i - 1]) {
                        const cNum = numberMatch[i - 1].match(/【請求項(\d+)】/);
                        claims.push({
                            number: cNum ? cNum[1] : String(i),
                            text: claimText
                        });
                    } else {
                        claims.push({
                            number: String(i),
                            text: claimText
                        });
                    }
                }
            }
        }

        // --- Extract description paragraphs ---
        let descriptionParagraphs = [];
        const descSection = text.match(/【発明の詳細な説明】[\s\S]*/);
        if (descSection) {
            const descText = descSection[0];
            // Split by paragraph numbers 【０００１】 etc.
            const paraRegex = /【(\d{4})】\s*\n([\s\S]*?)(?=【\d{4}】|$)/g;
            let paraMatch;
            while ((paraMatch = paraRegex.exec(descText)) !== null) {
                const paraText = paraMatch[2].trim();
                if (paraText) {
                    descriptionParagraphs.push({
                        number: paraMatch[1],
                        text: paraText
                    });
                }
            }
        }

        // --- Extract abstract (if available on this page) ---
        let abstractText = null;
        const abstractMatch = text.match(/\(57\)【要約】[\s\S]*?(?=\n\(?\d{2}\)?【|【選択図】|$)/);
        if (abstractMatch) {
            abstractText = abstractMatch[0].replace(/\(57\)【要約】\s*\n/, '').trim();
        }

        // Build the id from what we have
        const id = patentId || patentNumber || publicationNumber || '';

        return {
            id: id,
            title: title,
            patent_number: patentNumber,
            publication_type: publicationType,
            application_number: applicationNumber,
            filing_date: filingDate,
            publication_number: publicationNumber,
            publication_date: publicationDate,
            registration_date: registrationDate,
            legal_status: legalStatus,
            applicants: applicants.length > 0 ? applicants : null,
            inventors: inventors.length > 0 ? inventors : null,
            ipc_classifications: ipcClassifications.length > 0 ? ipcClassifications : null,
            f_terms: fTerms.length > 0 ? fTerms : null,
            claims: claims.length > 0 ? claims : null,
            description_paragraphs: descriptionParagraphs.length > 0 ? descriptionParagraphs : null,
            abstract: abstractText,
            url: window.location.href
        };
    } catch(e) {
        return { error: e.message };
    }
})()
