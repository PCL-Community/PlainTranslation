mod extract;
mod model;
mod render;
mod text;

pub use extract::extract;
pub use model::*;
pub use render::render;

#[cfg(test)]
mod tests {
    use super::*;

    fn wpf_sample() -> &'static str {
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
<!-- header comment -->\r\n\
<ResourceDictionary xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"\r\n\
                    xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"\r\n\
                    xmlns:sys=\"clr-namespace:System;assembly=mscorlib\">\r\n\
    <sys:String x:Key=\"Greeting\">Hello &amp; welcome</sys:String>\r\n\
    <sys:String x:Key=\"Multiline\" xml:space=\"preserve\">Line one\nLine two</sys:String>\r\n\
    <sys:String x:Key=\"Escaped\">{}{literal}</sys:String>\r\n\
    <sys:String x:Key=\"Complex\">Hello <Run>world</Run></sys:String>\r\n\
    <sys:String x:Key=\"NoPreserve\"> padded </sys:String>\r\n\
    <SolidColorBrush x:Key=\"Brush\" Color=\"Red\" />\r\n\
</ResourceDictionary>\r\n"
    }

    fn avalonia_sample() -> &'static str {
        "<ResourceDictionary xmlns=\"https://github.com/avaloniaui\"\n\
             xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\">\n\
  <x:String x:Key=\"Title\">Avalonia <![CDATA[<tag>]]></x:String>\n\
  <x:String x:Key=\"Brace\">{\"{0} items\"}</x:String>\n\
</ResourceDictionary>\n"
    }

    #[test]
    fn extracts_wpf_units_and_marks_complex_readonly() {
        let ex = extract(wpf_sample().as_bytes()).unwrap();
        assert!(ex.eol_crlf);
        let keys: Vec<&str> = ex.units.iter().map(|u| u.key.as_str()).collect();
        assert_eq!(keys, vec!["Greeting", "Multiline", "Escaped"]);
        assert_eq!(ex.units[0].text, "Hello & welcome");
        assert_eq!(ex.units[1].text, "Line one\nLine two");
        assert_eq!(ex.units[2].text, "{literal}");
        let unsupported: Vec<Option<&str>> = ex
            .unsupported
            .iter()
            .map(|u| u.key.as_deref())
            .collect();
        assert_eq!(unsupported, vec![Some("Complex"), Some("NoPreserve")]);
    }

    #[test]
    fn extracts_avalonia_cdata_and_markup() {
        let ex = extract(avalonia_sample().as_bytes()).unwrap();
        assert_eq!(ex.units.len(), 1);
        assert_eq!(ex.units[0].key, "Title");
        assert_eq!(ex.units[0].text, "Avalonia <tag>");
        assert_eq!(ex.unsupported.len(), 1);
        assert_eq!(ex.unsupported[0].key.as_deref(), Some("Brace"));
        assert!(ex.unsupported[0].reason.contains("markup"));
    }

    #[test]
    fn render_only_changes_target_span_and_preserves_bytes() {
        let input = wpf_sample().as_bytes();
        let ex = extract(input).unwrap();
        let out = render(
            input,
            &[Replacement {
                key: "Greeting".into(),
                expected_text_hash: ex.units[0].text_hash.clone(),
                new_text: "Hallo & willkommen <all>".into(),
            }],
        )
        .unwrap();
        assert_eq!(out.report.applied, vec!["Greeting"]);
        assert!(out.report.conflicts.is_empty());
        let rendered = String::from_utf8(out.rendered.clone()).unwrap();
        assert!(rendered.contains("<sys:String x:Key=\"Greeting\">Hallo &amp; willkommen &lt;all&gt;</sys:String>"));
        assert!(rendered.contains("<!-- header comment -->"));
        assert!(rendered.contains("<sys:String x:Key=\"Complex\">Hello <Run>world</Run></sys:String>"));
        assert_eq!(
            rendered.as_bytes().iter().filter(|b| **b == b'\r').count(),
            input.iter().filter(|b| **b == b'\r').count()
        );
    }

    #[test]
    fn render_preserves_crlf_and_escapes_leading_brace() {
        let input = wpf_sample().as_bytes();
        let ex = extract(input).unwrap();
        let multiline = ex.units.iter().find(|u| u.key == "Multiline").unwrap();
        let out = render(
            input,
            &[Replacement {
                key: "Multiline".into(),
                expected_text_hash: multiline.text_hash.clone(),
                new_text: "Zeile eins\nZeile zwei".into(),
            }],
        )
        .unwrap();
        let rendered = String::from_utf8(out.rendered).unwrap();
        assert!(rendered.contains(">Zeile eins\r\nZeile zwei</sys:String>"));

        let escaped = ex.units.iter().find(|u| u.key == "Escaped").unwrap();
        let out = render(
            input,
            &[Replacement {
                key: "Escaped".into(),
                expected_text_hash: escaped.text_hash.clone(),
                new_text: "{neu}".into(),
            }],
        )
        .unwrap();
        let rendered = String::from_utf8(out.rendered).unwrap();
        assert!(rendered.contains(">{}{neu}</sys:String>"));
    }

    #[test]
    fn render_detects_stale_hash_and_whitespace_conflicts() {
        let input = wpf_sample().as_bytes();
        let out = render(
            input,
            &[Replacement {
                key: "Greeting".into(),
                expected_text_hash: "deadbeef".into(),
                new_text: "Hi".into(),
            }],
        )
        .unwrap();
        assert!(out.report.applied.is_empty());
        assert_eq!(out.report.conflicts[0].reason, "text_changed");

        let ex = extract(input).unwrap();
        let greeting = ex.units.iter().find(|u| u.key == "Greeting").unwrap();
        let out = render(
            input,
            &[Replacement {
                key: "Greeting".into(),
                expected_text_hash: greeting.text_hash.clone(),
                new_text: "\nbad".into(),
            }],
        )
        .unwrap();
        assert_eq!(out.report.conflicts[0].reason, "whitespace_not_preserved");
    }

    #[test]
    fn rejects_doctype_unknown_entity_duplicate_and_wrong_root() {
        let xxe = b"<?xml version=\"1.0\"?><!DOCTYPE foo [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><ResourceDictionary xmlns=\"https://github.com/avaloniaui\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"><x:String x:Key=\"a\">&xxe;</x:String></ResourceDictionary>";
        assert!(matches!(extract(xxe), Err(XamlError::DoctypeNotAllowed)));

        let unknown = b"<ResourceDictionary xmlns=\"https://github.com/avaloniaui\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"><x:String x:Key=\"a\">&nope;</x:String></ResourceDictionary>";
        assert!(matches!(extract(unknown), Err(XamlError::UnknownEntity(_))));

        let dup = b"<ResourceDictionary xmlns=\"https://github.com/avaloniaui\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\"><x:String x:Key=\"a\">1</x:String><x:String x:Key=\"a\">2</x:String></ResourceDictionary>";
        assert!(matches!(extract(dup), Err(XamlError::DuplicateKey(_))));

        let wrong = b"<Grid xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\"/>";
        assert!(matches!(extract(wrong), Err(XamlError::UnsupportedRoot(_))));
    }

    #[test]
    fn rejects_invalid_utf8_oversize_and_bom_preserved() {
        assert!(matches!(extract(&[0xFF, 0xFE, 0x00]), Err(XamlError::UnsupportedEncoding)));
        assert!(matches!(extract(&[0xC3, 0x28]), Err(XamlError::InvalidUtf8)));
        let huge = vec![b' '; MAX_FILE_BYTES + 1];
        assert!(matches!(extract(&huge), Err(XamlError::TooLarge)));

        let mut with_bom = vec![0xEF, 0xBB, 0xBF];
        with_bom.extend_from_slice(avalonia_sample().as_bytes());
        let ex = extract(&with_bom).unwrap();
        let out = render(
            &with_bom,
            &[Replacement {
                key: "Title".into(),
                expected_text_hash: ex.units[0].text_hash.clone(),
                new_text: "Titel".into(),
            }],
        )
        .unwrap();
        assert!(out.rendered.starts_with(&[0xEF, 0xBB, 0xBF]));
    }
}
