//! Minimal EPUB 3 writer: a title, an ordered chapter list and one zip.

use crate::error::{CoreError, Result};
use pulldown_cmark::{html, Options, Parser};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

pub struct EpubChapter {
    pub title: String,
    pub markdown: String,
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn xhtml(title: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><meta charset=\"utf-8\"/><title>{}</title></head><body>{}</body></html>",
        esc(title),
        body
    )
}

fn render(markdown: &str) -> String {
    let mut out = String::new();
    html::push_html(&mut out, Parser::new_ext(markdown, Options::ENABLE_STRIKETHROUGH));
    out
}

fn zip_err(e: impl std::fmt::Display) -> CoreError {
    CoreError::Other(format!("epub: {e}"))
}

pub fn build_epub(title: &str, id: &str, chapters: &[EpubChapter]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut put = |name: &str, data: &str, opts: SimpleFileOptions| -> Result<()> {
        zip.start_file(name, opts).map_err(zip_err)?;
        zip.write_all(data.as_bytes()).map_err(zip_err)
    };

    put("mimetype", "application/epub+zip", stored)?;
    put(
        "META-INF/container.xml",
        "<?xml version=\"1.0\"?><container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>",
        deflated,
    )?;

    let mut manifest = String::new();
    let mut spine = String::new();
    let mut nav = String::new();
    for (i, chapter) in chapters.iter().enumerate() {
        let file = format!("ch{:03}.xhtml", i + 1);
        let body = format!("<h1>{}</h1>{}", esc(&chapter.title), render(&chapter.markdown));
        put(&format!("OEBPS/{file}"), &xhtml(&chapter.title, &body), deflated)?;
        manifest.push_str(&format!("<item id=\"c{i}\" href=\"{file}\" media-type=\"application/xhtml+xml\"/>"));
        spine.push_str(&format!("<itemref idref=\"c{i}\"/>"));
        nav.push_str(&format!("<li><a href=\"{file}\">{}</a></li>", esc(&chapter.title)));
    }
    put(
        "OEBPS/nav.xhtml",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><meta charset=\"utf-8\"/><title>{t}</title></head><body><nav epub:type=\"toc\"><h1>{t}</h1><ol>{nav}</ol></nav></body></html>",
            t = esc(title)
        ),
        deflated,
    )?;
    put(
        "OEBPS/content.opf",
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"uid\">urn:grafium:{id}</dc:identifier><dc:title>{t}</dc:title><dc:language>en</dc:language><meta property=\"dcterms:modified\">2000-01-01T00:00:00Z</meta></metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>{manifest}</manifest><spine>{spine}</spine></package>",
            t = esc(title),
            id = esc(id)
        ),
        deflated,
    )?;
    Ok(zip.finish().map_err(zip_err)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epub_is_a_zip_with_ordered_chapters() {
        let bytes = build_epub(
            "Saga & Co",
            "b1",
            &[
                EpubChapter { title: "One".into(), markdown: "Hello **there**".into() },
                EpubChapter { title: "Two".into(), markdown: "Bye".into() },
            ],
        )
        .unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(zip.by_index(0).unwrap().name(), "mimetype");
        let mut opf = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("OEBPS/content.opf").unwrap(), &mut opf).unwrap();
        assert!(opf.contains("Saga &amp; Co") && opf.find("c0").unwrap() < opf.find("c1").unwrap());
        let mut ch = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("OEBPS/ch001.xhtml").unwrap(), &mut ch).unwrap();
        assert!(ch.contains("<strong>there</strong>"));
    }
}
