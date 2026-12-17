use regex::Regex;
use syn::{Item, TraitItem, Visibility};

use super::Selector;
use crate::engine::{Cx, Finding, Mutation, Rule};
use crate::manifest::{
    Manifest, MembersCheck, MembersRule, NamingCheck, NamingRule, SourceProbe, SurfaceCheck,
    SurfaceRule,
};
use crate::pattern::{Captures, render};
use crate::syntax::{
    Site, async_fns, attributes, banned_calls, ident_lines, line_of, manifest_cfg_lines,
    unsafe_lines,
};
use crate::tree::is_test_file;

pub(super) fn compile(
    manifest: &Manifest,
    errors: &mut Vec<String>,
    rules: &mut Vec<Box<dyn Rule>>,
) {
    for rule in manifest
        .naming
        .iter()
        .filter(|rule| rule.check == NamingCheck::Declares)
    {
        if rule.name.is_none() {
            errors.push(format!("[{}] a `declares` rule needs a `name`", rule.id));
        }
        rules.push(Box::new(Declares {
            selector: Selector::new(&rule.id, &rule.paths, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
    for rule in &manifest.surface {
        rules.push(Box::new(Surface {
            selector: Selector::new(&rule.id, &rule.paths, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
    for rule in &manifest.members {
        let missing = match rule.check {
            MembersCheck::MaxLines if rule.max_lines.is_none() => Some("max_lines"),
            MembersCheck::AttributesOnly if rule.attributes.is_empty() => Some("attributes"),
            MembersCheck::RootsOnly if rule.roots.is_empty() => Some("roots"),
            MembersCheck::TargetCfg if rule.predicates.is_empty() => Some("predicates"),
            _ => None,
        };
        if let Some(field) = missing {
            errors.push(format!("[{}] this check needs `{field}`", rule.id));
        }
        rules.push(Box::new(Members {
            selector: Selector::new(&rule.id, &rule.paths, &rule.except, errors),
            rule: rule.clone(),
        }));
    }
}

fn finding(id: &str, message: &str, file: &str, line: usize, detail: String) -> Finding {
    Finding {
        file: file.to_owned(),
        line,
        rule: id.to_owned(),
        detail,
        message: message.to_owned(),
    }
}

fn selected<'a>(
    cx: &'a Cx<'_>,
    selector: &'a Selector,
    skip_tests: bool,
) -> impl Iterator<Item = (&'a str, &'a syn::File, Captures)> + 'a {
    cx.rust_files().filter_map(move |(path, file)| {
        if skip_tests && is_test_file(path) {
            return None;
        }
        selector
            .captures(path)
            .map(|captures| (path, file, captures))
    })
}

fn write_probe(probe: &SourceProbe) -> Mutation {
    Mutation::WriteFile {
        path: probe.path.clone(),
        content: probe.content(),
    }
}

fn is_pub(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

/// The file declares, publicly, the identifier its folder names (`todo/root.rs` → `TodoRoot`).
struct Declares {
    rule: NamingRule,
    selector: Selector,
}

impl Rule for Declares {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "naming"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        let Some(template) = &self.rule.name else {
            return;
        };
        for (path, file, captures) in selected(cx, &self.selector, true) {
            let expected = match render(template, &captures) {
                Ok(expected) => expected,
                Err(error) => {
                    out.push(finding(&self.rule.id, &self.rule.message, path, 1, error));
                    continue;
                }
            };
            let declared = file.items.iter().any(|item| match item {
                Item::Struct(item) => is_pub(&item.vis) && item.ident == expected,
                Item::Enum(item) => is_pub(&item.vis) && item.ident == expected,
                Item::Type(item) => is_pub(&item.vis) && item.ident == expected,
                _ => false,
            });
            if !declared {
                out.push(finding(
                    &self.rule.id,
                    &self.rule.message,
                    path,
                    1,
                    format!(
                        "`{path}` must declare `pub struct {expected}` (or a pub enum of that name)"
                    ),
                ));
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        selected(cx, &self.selector, true).next().is_some()
    }

    fn probe(&self) -> Mutation {
        write_probe(&self.rule.probe)
    }
}

/// What a file may export.
struct Surface {
    rule: SurfaceRule,
    selector: Selector,
}

impl Surface {
    fn report(&self, out: &mut Vec<Finding>, path: &str, line: usize, detail: String) {
        out.push(finding(
            &self.rule.id,
            &self.rule.message,
            path,
            line,
            detail,
        ));
    }

    fn check_one_handler(
        &self,
        path: &str,
        file: &syn::File,
        captures: &Captures,
        out: &mut Vec<Finding>,
    ) {
        let handlers: Vec<(String, usize)> = file
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Fn(function)
                    if is_pub(&function.vis)
                        && function.sig.ident.to_string().ends_with("_handler") =>
                {
                    Some((
                        function.sig.ident.to_string(),
                        line_of(function.sig.ident.span()),
                    ))
                }
                _ => None,
            })
            .collect();
        if handlers.len() != 1 {
            self.report(
                out,
                path,
                handlers.get(1).map_or(1, |(_, line)| *line),
                format!(
                    "a handler file exports exactly one `pub fn *_handler`; this one exports {}",
                    handlers.len()
                ),
            );
            return;
        }
        if let Some(template) = &self.rule.name
            && let Ok(expected) = render(template, captures)
            && let Some((name, line)) = handlers.first()
            && *name != expected
        {
            self.report(
                out,
                path,
                *line,
                format!("the handler is `{name}`; it is named `{expected}`"),
            );
        }
    }

    fn check_modules_only(
        &self,
        path: &str,
        file: &syn::File,
        captures: &Captures,
        out: &mut Vec<Finding>,
    ) {
        let pattern = self
            .rule
            .name
            .as_deref()
            .and_then(|template| render(template, captures).ok())
            .and_then(|source| Regex::new(&source).ok());
        for item in &file.items {
            match item {
                Item::Mod(module) if is_pub(&module.vis) => {
                    let name = module.ident.to_string();
                    if !pattern
                        .as_ref()
                        .is_some_and(|pattern| pattern.is_match(&name))
                    {
                        self.report(
                            out,
                            path,
                            line_of(module.ident.span()),
                            format!("`pub mod {name}` is not a grant this surface may declare"),
                        );
                    }
                }
                other => self.report(
                    out,
                    path,
                    item_line(other),
                    format!(
                        "this surface declares only `pub mod` grants; found {}",
                        item_kind(other)
                    ),
                ),
            }
        }
    }

    fn check_file(
        &self,
        path: &str,
        file: &syn::File,
        captures: &Captures,
        out: &mut Vec<Finding>,
    ) {
        let push = |out: &mut Vec<Finding>, line: usize, detail: String| {
            out.push(finding(
                &self.rule.id,
                &self.rule.message,
                path,
                line,
                detail,
            ));
        };
        match self.rule.check {
            SurfaceCheck::OneHandler => self.check_one_handler(path, file, captures, out),
            SurfaceCheck::ModulesOnly => self.check_modules_only(path, file, captures, out),
            SurfaceCheck::DeclarationsOnly => {
                for item in &file.items {
                    if matches!(
                        item,
                        Item::Fn(_)
                            | Item::Const(_)
                            | Item::Static(_)
                            | Item::Impl(_)
                            | Item::Macro(_)
                    ) {
                        push(
                            out,
                            item_line(item),
                            format!(
                                "a port declares traits and types; found {}",
                                item_kind(item)
                            ),
                        );
                    }
                }
            }
            SurfaceCheck::ReexportsOnly => {
                for item in &file.items {
                    if !matches!(item, Item::Use(_)) {
                        push(
                            out,
                            item_line(item),
                            format!("this file only re-exports; found {}", item_kind(item)),
                        );
                    }
                }
            }
            SurfaceCheck::TraitMethods => {
                for item in &file.items {
                    let Item::Trait(item_trait) = item else {
                        continue;
                    };
                    for trait_item in &item_trait.items {
                        if let TraitItem::Fn(method) = trait_item {
                            let name = method.sig.ident.to_string();
                            if !self.rule.allow.contains(&name) {
                                push(
                                    out,
                                    line_of(method.sig.ident.span()),
                                    format!(
                                        "`{}::{name}` is not in the port's vocabulary",
                                        item_trait.ident
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

fn item_kind(item: &Item) -> &'static str {
    match item {
        Item::Const(_) => "a const",
        Item::Enum(_) => "an enum",
        Item::ExternCrate(_) => "an extern crate",
        Item::Fn(_) => "a fn",
        Item::Impl(_) => "an impl block",
        Item::Macro(_) => "a macro item",
        Item::Mod(_) => "a private mod",
        Item::Static(_) => "a static",
        Item::Struct(_) => "a struct",
        Item::Trait(_) => "a trait",
        Item::Type(_) => "a type alias",
        Item::Use(_) => "a use (re-export)",
        _ => "an item",
    }
}

fn item_line(item: &Item) -> usize {
    use syn::spanned::Spanned;
    line_of(item.span())
}

impl Rule for Surface {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "surface"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, file, captures) in selected(cx, &self.selector, true) {
            self.check_file(path, file, &captures, out);
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        selected(cx, &self.selector, true).next().is_some()
    }

    fn probe(&self) -> Mutation {
        write_probe(&self.rule.probe)
    }
}

/// Banned calls and declarations (clippy's lints made per-tier and unsuppressible).
struct Members {
    rule: MembersRule,
    selector: Selector,
}

const PRIMITIVES: &[&str] = &[
    "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64",
    "i128", "isize", "f32", "f64",
];

impl Members {
    fn oversized(&self, cx: &Cx<'_>, path: &str) -> Vec<Site> {
        let lines = cx
            .tree
            .files
            .get(path)
            .map_or(0, |text| text.lines().count());
        match self.rule.max_lines {
            Some(max) if lines > max => vec![Site {
                name: format!("{lines} lines; the ceiling is {max}"),
                line: max + 1,
            }],
            _ => Vec::new(),
        }
    }

    fn foreign_roots(
        &self,
        cx: &Cx<'_>,
        path: &str,
        file: &syn::File,
        captures: &Captures,
    ) -> Vec<Site> {
        let allowed: Vec<String> = self
            .rule
            .roots
            .iter()
            .filter_map(|template| render(template, captures).ok())
            .collect();
        cx.paths_of(path, file, false)
            .iter()
            .filter_map(|found| {
                let root = found.path.split("::").next().unwrap_or_default();
                let names_a_crate = root.starts_with(|c: char| c.is_ascii_lowercase());
                let allowed = allowed.iter().any(|name| name == root) || PRIMITIVES.contains(&root);
                (names_a_crate && !allowed).then(|| Site {
                    name: found.path.clone(),
                    line: found.line,
                })
            })
            .collect()
    }

    /// Every selected Rust file and Cargo.toml, tests included.
    fn cfg_files<'a>(&'a self, cx: &'a Cx<'_>) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        cx.tree.files.iter().filter_map(move |(path, text)| {
            let kind = path.ends_with(".rs") || path.ends_with("/Cargo.toml");
            (kind && self.selector.captures(path).is_some())
                .then_some((path.as_str(), text.as_str()))
        })
    }

    fn check_target_cfg(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        for (path, text) in self.cfg_files(cx) {
            let sites = if path.ends_with(".rs") {
                ident_lines(text, &self.rule.predicates)
            } else {
                manifest_cfg_lines(text, &self.rule.predicates)
            };
            for site in sites {
                out.push(finding(
                    &self.rule.id,
                    &self.rule.message,
                    path,
                    site.line,
                    format!("`cfg({} ..)` is not allowed here", site.name),
                ));
            }
        }
    }
}

impl Rule for Members {
    fn id(&self) -> &str {
        &self.rule.id
    }

    fn family(&self) -> &'static str {
        "members"
    }

    fn check(&self, cx: &Cx<'_>, out: &mut Vec<Finding>) {
        if self.rule.check == MembersCheck::TargetCfg {
            self.check_target_cfg(cx, out);
            return;
        }
        let skip_tests = self.rule.check != MembersCheck::NoUnsafe;
        for (path, file, captures) in selected(cx, &self.selector, skip_tests) {
            let sites = match self.rule.check {
                MembersCheck::MaxLines => self.oversized(cx, path),
                MembersCheck::AttributesOnly => attributes(file)
                    .into_iter()
                    .filter(|site| !self.rule.attributes.contains(&site.name))
                    .map(|mut site| {
                        site.name = format!("#[{}]", site.name);
                        site
                    })
                    .collect(),
                MembersCheck::RootsOnly => self.foreign_roots(cx, path, file, &captures),
                MembersCheck::NoUnsafe => cx
                    .tree
                    .files
                    .get(path)
                    .map_or_default(|text| unsafe_lines(text))
                    .into_iter()
                    .map(|line| Site {
                        name: "unsafe".to_owned(),
                        line,
                    })
                    .collect(),
                MembersCheck::BannedCalls => {
                    banned_calls(file, &self.rule.methods, &self.rule.macros)
                }
                MembersCheck::TargetCfg => Vec::new(),
                MembersCheck::NoAsync => async_fns(file)
                    .into_iter()
                    .map(|mut site| {
                        site.name = format!("async fn {}", site.name);
                        site
                    })
                    .collect(),
            };
            for site in sites {
                out.push(finding(
                    &self.rule.id,
                    &self.rule.message,
                    path,
                    site.line,
                    if self.rule.check == MembersCheck::MaxLines {
                        site.name
                    } else {
                        format!("`{}` is not allowed here", site.name)
                    },
                ));
            }
        }
    }

    fn selects(&self, cx: &Cx<'_>) -> bool {
        if self.rule.check == MembersCheck::TargetCfg {
            return self.cfg_files(cx).next().is_some();
        }
        selected(
            cx,
            &self.selector,
            self.rule.check != MembersCheck::NoUnsafe,
        )
        .next()
        .is_some()
    }

    fn probe(&self) -> Mutation {
        write_probe(&self.rule.probe)
    }
}
