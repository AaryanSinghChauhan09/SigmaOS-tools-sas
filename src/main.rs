//! SigmaOS-tools-sas — SAS DATA-step variable declaration CLI.
//!
//! Commands:
//!   declare <spec-file>     spec lines: `name N` (numeric) or `name C<len>`
//!                           optional `label="..."` `format=...` suffixes
//!   vars                   print supported variable syntax (help)

use std::io::Write;
use std::process::ExitCode;
use tools_sas::SasVariable;

fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    for c in line.chars() {
        match c {
            '"' => {
                in_q = !in_q;
                cur.push(c);
            }
            c if c.is_whitespace() && !in_q => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn parse_line(line: &str) -> Result<SasVariable, String> {
    let mut parts = tokens(line).into_iter();
    let name = parts.next().ok_or("empty line")?;
    if name.starts_with('#') {
        return Err("comment".to_string());
    }
    let ty = parts.next().ok_or("missing type")?;
    let mut var = if let Some(rest) = ty.strip_prefix('C') {
        let len: u32 = rest.parse().map_err(|_| format!("bad char len: {ty}"))?;
        SasVariable::character(&name, len)
    } else if ty.eq_ignore_ascii_case("n") || ty.eq_ignore_ascii_case("numeric") {
        SasVariable::numeric(&name)
    } else {
        return Err(format!("bad type: {ty} (use N or C<len>)"));
    };
    for p in parts {
        if let Some(l) = p.strip_prefix("label=") {
            var = var.with_label(l.trim_matches('"'));
        } else if let Some(f) = p.strip_prefix("format=") {
            var = var.with_format(f);
        } else {
            return Err(format!("unknown attribute: {p}"));
        }
    }
    Ok(var)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("declare") || args.len() < 2 {
        eprintln!("usage: sas declare <spec-file>");
        return ExitCode::from(2);
    }
    let text = match std::fs::read_to_string(&args[1]) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error reading {}: {e}", args[1]);
            return ExitCode::FAILURE;
        }
    };
    let mut vars = Vec::new();
    let mut lineno = 0;
    for line in text.lines() {
        lineno += 1;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        match parse_line(line) {
            Ok(v) => vars.push(v),
            Err(e) if e == "comment" => {}
            Err(e) => {
                eprintln!("{}:{}: {e}", args[1], lineno);
                return ExitCode::FAILURE;
            }
        }
    }
    let out = std::io::stdout();
    let mut w = out.lock();
    writeln!(w, "DATA _tmp;").ok();
    for v in &vars {
        writeln!(w, "{}", v.sas_declaration()).ok();
    }
    writeln!(w, "RUN;").ok();
    ExitCode::SUCCESS
}
