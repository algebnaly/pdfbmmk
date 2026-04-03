use base64::{engine::general_purpose::STANDARD, Engine as _};
use clap::{Parser, Subcommand};
use lopdf::{Document, Object, Dictionary, StringFormat};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::process::Command;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Extract chapters from PDF using multimodal API
    Extract {
        /// Path to the input PDF file
        #[arg(short, long)]
        input: String,

        /// Path to the output JSON file
        #[arg(short, long, default_value = "chapters.json")]
        output: String,

        /// API Base URL
        #[arg(short, long, default_value = "http://localhost:6000")]
        api_base: String,
    },
    /// Write chapters from JSON into PDF as bookmarks
    Write {
        /// Path to the input PDF file
        #[arg(short, long)]
        input: String,

        /// Path to the chapters JSON file
        #[arg(short, long, default_value = "chapters.json")]
        chapters: String,

        /// Path for the output bookmarked PDF
        #[arg(short, long)]
        output: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImageRequest {
    image_base64: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TocEntry {
    level: i32,
    chapter_number: Option<String>,
    title: String,
    logical_page: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TocResponse {
    is_toc_page: bool,
    continue_next: bool,
    entries: Vec<TocEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageNumberResponse {
    logical_page: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct FinalChapter {
    level: i32,
    #[serde(rename = "chapterNumber")]
    chapter_number: Option<String>,
    title: String,
    #[serde(rename = "logicalPage")]
    logical_page: i32,
    #[serde(rename = "physicalPage")]
    physical_page: i32,
}

fn utf8_to_pdf_utf16be(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xFE, 0xFF]; // BOM
    for code_unit in text.encode_utf16() {
        bytes.extend_from_slice(&code_unit.to_be_bytes());
    }
    bytes
}

async fn render_page_to_base64(pdf_path: &str, page_num: u32, dpi: u32) -> Result<String, Box<dyn std::error::Error>> {
    let temp_base = format!("temp_page_{}.png", page_num);
    let output = Command::new("pdftoppm")
        .args([
            "-f", &page_num.to_string(),
            "-l", &page_num.to_string(),
            "-r", &dpi.to_string(),
            "-singlefile",
            "-png",
            pdf_path,
            &temp_base.replace(".png", ""),
        ])
        .output()?;

    if !output.status.success() {
        return Err(format!("pdftoppm failed: {}", String::from_utf8_lossy(&output.stderr)).into());
    }

    let bytes = fs::read(&temp_base)?;
    fs::remove_file(&temp_base)?;

    Ok(STANDARD.encode(bytes))
}

async fn get_page_image_safe(pdf_path: &str, page_num: u32) -> Result<String, Box<dyn std::error::Error>> {
    let mut b64 = render_page_to_base64(pdf_path, page_num, 400).await?;
    if b64.len() > 16 * 1024 * 1024 {
        println!("Page {} image too large at 400 DPI, falling back to 150 DPI...", page_num);
        b64 = render_page_to_base64(pdf_path, page_num, 150).await?;
    }
    Ok(b64)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let client = reqwest::Client::new();

    match args.command {
        Commands::Extract { input, output, api_base } => {
            println!("Opening PDF: {}", input);
            let doc = Document::load(&input)?;
            let total_pages = doc.get_pages().len() as u32;
            println!("Total pages: {}", total_pages);

            let mut all_entries: Vec<TocEntry> = Vec::new();
            let mut toc_end_page = 0;

            println!("--- Phase 1: Extracting Table of Contents ---");
            for page_num in 1..=20 {
                if page_num > total_pages { break; }
                println!("Analyzing page {}/{} for TOC...", page_num, total_pages);
                let image_b64 = get_page_image_safe(&input, page_num).await?;
                let response = client
                    .post(format!("{}/analyzeToc", api_base))
                    .json(&ImageRequest { image_base64: image_b64 })
                    .send()
                    .await?;

                if !response.status().is_success() { continue; }
                let res: TocResponse = response.json().await?;
                if res.is_toc_page {
                    println!("  Found TOC! Collected {} entries.", res.entries.len());
                    all_entries.extend(res.entries);
                    toc_end_page = page_num;
                    if !res.continue_next { break; }
                } else if !all_entries.is_empty() { break; }
            }

            if all_entries.is_empty() { return Ok(()); }

            println!("\n--- Phase 2: Calculating Page Offset ---");
            let mut offset = 0;
            let target_page = (toc_end_page + 10).min(total_pages);
            let image_b64 = get_page_image_safe(&input, target_page).await?;
            let response = client
                .post(format!("{}/extractPageNumber", api_base))
                .json(&ImageRequest { image_base64: image_b64 })
                .send()
                .await?;

            if response.status().is_success() {
                let res: PageNumberResponse = response.json().await?;
                if let Some(logical_page) = res.logical_page {
                    offset = (target_page as i32) - logical_page;
                    println!("  Success: Offset={}", offset);
                }
            }

            let chapters: Vec<FinalChapter> = all_entries.into_iter().map(|e| FinalChapter {
                physical_page: e.logical_page + offset,
                level: e.level,
                chapter_number: e.chapter_number,
                title: e.title,
                logical_page: e.logical_page,
            }).collect();

            let json_output = serde_json::to_string_pretty(&chapters)?;
            let mut file = File::create(&output)?;
            file.write_all(json_output.as_bytes())?;
            println!("Saved results to {}", output);
        }
        Commands::Write { input, chapters, output } => {
            println!("Writing bookmarks to PDF...");
            let mut doc = Document::load(&input)?;
            let json_content = fs::read_to_string(&chapters)?;
            let chapters_data: Vec<FinalChapter> = serde_json::from_str(&json_content)?;

            let pages = doc.get_pages();
            let mut outline_ids = Vec::new();

            for chapter in &chapters_data {
                let page_id = match pages.get(&(chapter.physical_page as u32)) {
                    Some(id) => *id,
                    None => {
                        println!("Warning: Page {} not found for chapter {}", chapter.physical_page, chapter.title);
                        continue;
                    }
                };

                let title = match &chapter.chapter_number {
                    Some(num) => format!("{} {}", num, chapter.title),
                    None => chapter.title.clone(),
                };

                let mut item = Dictionary::new();
                item.set(b"Title", Object::String(utf8_to_pdf_utf16be(&title), StringFormat::Hexadecimal));
                item.set(b"Dest", vec![Object::Reference(page_id), Object::Name(b"XYZ".to_vec()), Object::Null, Object::Null, Object::Null]);
                
                let item_id = doc.add_object(item);
                outline_ids.push((item_id, chapter.level));
            }

            if outline_ids.is_empty() { return Ok(()); }

            // Build hierarchy
            let outlines_dict_id = doc.add_object(Dictionary::new());
            let mut root_children = Vec::new();
            
            for i in 0..outline_ids.len() {
                let (current_id, current_level) = outline_ids[i];
                let mut current_dict = doc.get_object(current_id)?.as_dict()?.clone();

                // Find Parent
                let mut parent_id = outlines_dict_id;
                for j in (0..i).rev() {
                    if outline_ids[j].1 < current_level {
                        parent_id = outline_ids[j].0;
                        break;
                    }
                }
                current_dict.set(b"Parent", Object::Reference(parent_id));

                // Find Prev
                for j in (0..i).rev() {
                    if outline_ids[j].1 == current_level {
                        let mut prev_parent = outlines_dict_id;
                        for k in (0..j).rev() {
                            if outline_ids[k].1 < current_level {
                                prev_parent = outline_ids[k].0;
                                break;
                            }
                        }
                        if prev_parent == parent_id {
                            current_dict.set(b"Prev", Object::Reference(outline_ids[j].0));
                            let mut prev_dict = doc.get_object(outline_ids[j].0)?.as_dict()?.clone();
                            prev_dict.set(b"Next", Object::Reference(current_id));
                            doc.set_object(outline_ids[j].0, Object::Dictionary(prev_dict));
                            break;
                        }
                    }
                    if outline_ids[j].1 < current_level { break; }
                }

                // Add to Parent's First/Last
                if parent_id == outlines_dict_id {
                    root_children.push(current_id);
                } else {
                    let mut parent_dict = doc.get_object(parent_id)?.as_dict()?.clone();
                    if !parent_dict.has(b"First") {
                        parent_dict.set(b"First", Object::Reference(current_id));
                    }
                    parent_dict.set(b"Last", Object::Reference(current_id));
                    let count = parent_dict.get(b"Count").and_then(|o| o.as_i64()).unwrap_or(0);
                    parent_dict.set(b"Count", Object::Integer(count + 1));
                    doc.set_object(parent_id, Object::Dictionary(parent_dict));
                }

                doc.set_object(current_id, Object::Dictionary(current_dict));
            }

            // Finalize Root Outlines
            let mut outlines_dict = doc.get_object(outlines_dict_id)?.as_dict()?.clone();
            if !root_children.is_empty() {
                outlines_dict.set(b"First", Object::Reference(*root_children.first().unwrap()));
                outlines_dict.set(b"Last", Object::Reference(*root_children.last().unwrap()));
                outlines_dict.set(b"Count", Object::Integer(root_children.len() as i64));
            }
            doc.set_object(outlines_dict_id, Object::Dictionary(outlines_dict));

            // Update Catalog
            let catalog_id = doc.trailer.get(b"Root")?.as_reference()?;
            let mut catalog = doc.get_object(catalog_id)?.as_dict()?.clone();
            catalog.set(b"Outlines", Object::Reference(outlines_dict_id));
            catalog.set(b"PageMode", Object::Name(b"UseOutlines".to_vec()));
            doc.set_object(catalog_id, Object::Dictionary(catalog));

            println!("Saving bookmarked PDF to {}...", output);
            doc.save(&output)?;
            println!("Successfully saved bookmarked PDF.");
        }
    }

    Ok(())
}
