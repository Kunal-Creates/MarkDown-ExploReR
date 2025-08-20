use std::fs;
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug, Clone)]
enum MarkdownElement {
    Heading {
        level: usize,
        text: String,
        line: usize,
    },
    ListItem {
        indent: usize,
        text: String,
        line: usize,
    },
    Paragraph {
        text: String,
        line: usize,
    },
    CodeBlock {
        lang: Option<String>,
        content: String,
        line: usize,
    },
    EmptyLine {
        line: usize,
    },
}

struct MarkdownDocument {
    elements: Vec<MarkdownElement>,
    raw_lines: Vec<String>,
}

impl MarkdownDocument {
    fn parse(content: &str) -> Self {
        let raw_lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
        let mut elements = Vec::new();
        let mut in_code_block = false;
        let mut code_block_content = String::new();
        let mut code_block_lang = None;
        let mut code_block_start = 0;

        for (line_num, line) in raw_lines.iter().enumerate() {
            // Handle code blocks
            if line.starts_with("```") {
                if !in_code_block {
                    in_code_block = true;
                    code_block_start = line_num;
                    code_block_lang = if line.len() > 3 {
                        Some(line[3..].trim().to_string())
                    } else {
                        None
                    };
                    code_block_content.clear();
                } else {
                    elements.push(MarkdownElement::CodeBlock {
                        lang: code_block_lang.clone(),
                        content: code_block_content.clone(),
                        line: code_block_start,
                    });
                    in_code_block = false;
                    code_block_content.clear();
                }
                continue;
            }

            if in_code_block {
                if !code_block_content.is_empty() {
                    code_block_content.push('\n');
                }
                code_block_content.push_str(line);
                continue;
            }

            // Parse regular markdown elements
            if line.trim().is_empty() {
                elements.push(MarkdownElement::EmptyLine { line: line_num });
            } else if let Some(heading) = parse_heading(line) {
                elements.push(MarkdownElement::Heading {
                    level: heading.0,
                    text: heading.1,
                    line: line_num,
                });
            } else if let Some(list_item) = parse_list_item(line) {
                elements.push(MarkdownElement::ListItem {
                    indent: list_item.0,
                    text: list_item.1,
                    line: line_num,
                });
            } else {
                elements.push(MarkdownElement::Paragraph {
                    text: line.trim().to_string(),
                    line: line_num,
                });
            }
        }

        MarkdownDocument {
            elements,
            raw_lines,
        }
    }

    fn generate_outline(&self) -> Vec<(String, usize)> {
        let mut outline = Vec::new();
        let mut section_counter = vec![0; 6];

        for element in &self.elements {
            match element {
                MarkdownElement::Heading { level, text, line } => {
                    // Reset lower level counters
                    for i in *level..6 {
                        section_counter[i] = 0;
                    }
                    section_counter[*level - 1] += 1;

                    let mut number = String::new();
                    for i in 0..*level {
                        if section_counter[i] > 0 {
                            if !number.is_empty() {
                                number.push('.');
                            }
                            number.push_str(&section_counter[i].to_string());
                        }
                    }

                    let indent = "  ".repeat(*level - 1);
                    outline.push((format!("{}{} {}", indent, number, text), *line));
                }
                MarkdownElement::ListItem { indent, text, line } => {
                    let indent_str = "  ".repeat(*indent + 1);
                    outline.push((format!("{}• {}", indent_str, text), *line));
                }
                _ => {}
            }
        }

        outline
    }

    fn render_section(&self, start_line: usize, context_lines: usize) -> String {
        let mut output = String::new();
        let start = start_line.saturating_sub(context_lines);
        let end = (start_line + context_lines * 2).min(self.elements.len());

        for element in &self.elements {
            if let Some(line_num) = match element {
                MarkdownElement::Heading { line, .. }
                | MarkdownElement::ListItem { line, .. }
                | MarkdownElement::Paragraph { line, .. }
                | MarkdownElement::CodeBlock { line, .. }
                | MarkdownElement::EmptyLine { line } => Some(*line),
            } {
                if line_num >= start && line_num <= end {
                    output.push_str(&self.format_element(element));
                    output.push('\n');
                }
            }
        }

        output
    }

    fn format_element(&self, element: &MarkdownElement) -> String {
        match element {
            MarkdownElement::Heading { level, text, .. } => {
                let decorator = match level {
                    1 => "═",
                    2 => "─",
                    _ => "·",
                };
                let heading_marker = "#".repeat(*level);
                format!(
                    "\n\x1b[1;34m{} {}\x1b[0m\n\x1b[34m{}\x1b[0m",
                    heading_marker,
                    text,
                    decorator.repeat(text.len() + level + 1)
                )
            }
            MarkdownElement::ListItem { indent, text, .. } => {
                let indent_str = "  ".repeat(*indent);
                format!("{}• {}", indent_str, apply_inline_formatting(text))
            }
            MarkdownElement::Paragraph { text, .. } => apply_inline_formatting(text),
            MarkdownElement::CodeBlock { lang, content, .. } => {
                let lang_str = lang
                    .as_ref()
                    .map(|l| format!(" ({})", l))
                    .unwrap_or_default();
                format!("\x1b[90m```{}\n{}\n```\x1b[0m", lang_str, content)
            }
            MarkdownElement::EmptyLine { .. } => String::new(),
        }
    }

    fn render_full(&self) -> String {
        let mut output = String::new();
        for element in &self.elements {
            output.push_str(&self.format_element(element));
            output.push('\n');
        }
        output
    }
}

fn parse_heading(line: &str) -> Option<(usize, String)> {
    if line.starts_with('#') {
        let level = line.chars().take_while(|&c| c == '#').count();
        if level <= 6 {
            let text = line[level..].trim().to_string();
            return Some((level, text));
        }
    }
    None
}

fn parse_list_item(line: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start();
    let indent = (line.len() - trimmed.len()) / 2;

    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        Some((indent, trimmed[2..].to_string()))
    } else if trimmed.starts_with("• ") {
        Some((indent, trimmed[2..].to_string()))
    } else {
        // Check for numbered lists
        let mut chars = trimmed.chars();
        let mut num_digits = 0;
        while let Some(c) = chars.next() {
            if c.is_ascii_digit() {
                num_digits += 1;
            } else if c == '.' && num_digits > 0 {
                if chars.next() == Some(' ') {
                    return Some((indent, trimmed[num_digits + 2..].to_string()));
                }
                break;
            } else {
                break;
            }
        }
        None
    }
}

fn apply_inline_formatting(text: &str) -> String {
    let mut result = text.to_string();

    // Bold text
    while let Some(start) = result.find("**") {
        if let Some(end) = result[start + 2..].find("**") {
            let bold_text = &result[start + 2..start + 2 + end];
            let replacement = format!("\x1b[1m{}\x1b[0m", bold_text);
            result.replace_range(start..start + 4 + end, &replacement);
        } else {
            break;
        }
    }

    // Italic text
    while let Some(start) = result.find('*') {
        if let Some(end) = result[start + 1..].find('*') {
            let italic_text = &result[start + 1..start + 1 + end];
            let replacement = format!("\x1b[3m{}\x1b[0m", italic_text);
            result.replace_range(start..start + 2 + end, &replacement);
        } else {
            break;
        }
    }

    // Inline code
    while let Some(start) = result.find('`') {
        if let Some(end) = result[start + 1..].find('`') {
            let code_text = &result[start + 1..start + 1 + end];
            let replacement = format!("\x1b[90m{}\x1b[0m", code_text);
            result.replace_range(start..start + 2 + end, &replacement);
        } else {
            break;
        }
    }

    result
}

fn clear_screen() {
    print!("\x1b[2J\x1b[1;1H");
    io::stdout().flush().unwrap();
}

fn print_header(filename: &str) {
    println!("\x1b[1;36m╔══════════════════════════════════════════════════════╗\x1b[0m");
    println!("\x1b[1;36m║         📝 MARKDOWN EXPLORER - Rust Edition         ║\x1b[0m");
    println!("\x1b[1;36m╚══════════════════════════════════════════════════════╝\x1b[0m");
    println!("\x1b[33mFile: {}\x1b[0m", filename);
    println!("\x1b[90m{}\x1b[0m", "─".repeat(58));
}

fn print_menu() {
    println!("\n\x1b[1;32mCommands:\x1b[0m");
    println!("  \x1b[36m[o]\x1b[0m Show outline");
    println!("  \x1b[36m[j <number>]\x1b[0m Jump to section");
    println!("  \x1b[36m[p]\x1b[0m Preview full document");
    println!("  \x1b[36m[s <text>]\x1b[0m Search for text");
    println!("  \x1b[36m[q]\x1b[0m Quit");
    println!("\x1b[90m{}\x1b[0m", "─".repeat(58));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() != 2 {
        eprintln!("\x1b[31mUsage: {} <markdown_file.md>\x1b[0m", args[0]);
        std::process::exit(1);
    }

    let filename = &args[1];
    let path = Path::new(filename);

    if !path.exists() {
        eprintln!("\x1b[31mError: File '{}' not found\x1b[0m", filename);
        std::process::exit(1);
    }

    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(e) => {
            eprintln!("\x1b[31mError reading file: {}\x1b[0m", e);
            std::process::exit(1);
        }
    };

    let doc = MarkdownDocument::parse(&content);
    let outline = doc.generate_outline();

    clear_screen();
    print_header(filename);
    println!("\n\x1b[32m✓ Document loaded successfully!\x1b[0m");
    println!(
        "Found {} elements, {} outline items",
        doc.elements.len(),
        outline.len()
    );
    print_menu();

    loop {
        print!("\n\x1b[1;35m➜\x1b[0m ");
        io::stdout().flush().unwrap();

        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim();

        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "o" => {
                clear_screen();
                print_header(filename);
                println!("\n\x1b[1;33m📋 Document Outline:\x1b[0m\n");

                for (i, (item, _)) in outline.iter().enumerate() {
                    println!("\x1b[36m[{}]\x1b[0m {}", i + 1, item);
                }
                print_menu();
            }
            "j" => {
                if parts.len() < 2 {
                    println!("\x1b[31mPlease specify a section number\x1b[0m");
                    continue;
                }

                if let Ok(num) = parts[1].parse::<usize>() {
                    if num > 0 && num <= outline.len() {
                        let (title, line) = &outline[num - 1];
                        clear_screen();
                        print_header(filename);
                        println!("\n\x1b[1;33m📍 Section {}:\x1b[0m {}\n", num, title);
                        println!("{}", doc.render_section(*line, 5));
                        print_menu();
                    } else {
                        println!(
                            "\x1b[31mInvalid section number. Range: 1-{}\x1b[0m",
                            outline.len()
                        );
                    }
                } else {
                    println!("\x1b[31mInvalid number format\x1b[0m");
                }
            }
            "p" => {
                clear_screen();
                print_header(filename);
                println!("\n\x1b[1;33m📄 Full Document Preview:\x1b[0m\n");
                println!("{}", doc.render_full());
                print_menu();
            }
            "s" => {
                if parts.len() < 2 {
                    println!("\x1b[31mPlease specify search text\x1b[0m");
                    continue;
                }

                let search_term = parts[1..].join(" ").to_lowercase();
                clear_screen();
                print_header(filename);
                println!(
                    "\n\x1b[1;33m🔍 Search results for '{}':\x1b[0m\n",
                    search_term
                );

                let mut found = false;
                for (line_num, line) in doc.raw_lines.iter().enumerate() {
                    if line.to_lowercase().contains(&search_term) {
                        found = true;
                        println!(
                            "\x1b[36mLine {}:\x1b[0m {}",
                            line_num + 1,
                            line.replace(
                                &search_term,
                                &format!("\x1b[43;30m{}\x1b[0m", &search_term)
                            )
                        );
                    }
                }

                if !found {
                    println!("\x1b[31mNo matches found\x1b[0m");
                }
                print_menu();
            }
            "q" => {
                println!("\x1b[32mGoodbye! 👋\x1b[0m");
                break;
            }
            _ => {
                println!("\x1b[31mUnknown command. Use 'o', 'j', 'p', 's', or 'q'\x1b[0m");
            }
        }
    }
}
