//! The words the language knows: kinds, relations and line styles.

use serde::Serialize;

pub struct Kind {
    pub name: &'static str,
    pub glyph: &'static str,
    /// Part of the vendor's file name for the official icon.
    pub vendor: &'static str,
}

/// Sorted by name.
pub const KINDS: &[Kind] = &[
    Kind { name: "app", glyph: "window", vendor: "" },
    Kind { name: "azure.app_gateway", glyph: "gateway", vendor: "Application-Gateways" },
    Kind { name: "azure.app_insights", glyph: "pulse", vendor: "Application-Insights" },
    Kind { name: "azure.app_service", glyph: "web_app", vendor: "App-Services" },
    Kind { name: "azure.bastion", glyph: "bastion", vendor: "Bastions" },
    Kind { name: "azure.communication_services", glyph: "mail", vendor: "Azure-Communication-Services" },
    Kind { name: "azure.databricks", glyph: "lakehouse", vendor: "Azure-Databricks" },
    Kind { name: "azure.defender", glyph: "shield", vendor: "Microsoft-Defender-for-Cloud" },
    Kind { name: "azure.devops", glyph: "pipeline", vendor: "Azure-DevOps" },
    Kind { name: "azure.dns_resolver", glyph: "dns", vendor: "DNS-Private-Resolver" },
    Kind { name: "azure.dns_zone", glyph: "dns", vendor: "DNS-Zones" },
    Kind { name: "azure.entra_id", glyph: "directory", vendor: "Entra-ID-Protection" },
    Kind { name: "azure.expressroute", glyph: "circuit", vendor: "ExpressRoute-Circuits" },
    Kind { name: "azure.firewall", glyph: "firewall", vendor: "Firewalls" },
    Kind { name: "azure.key_vault", glyph: "vault", vendor: "Key-Vaults" },
    Kind { name: "azure.log_analytics", glyph: "log", vendor: "Log-Analytics-Workspaces" },
    Kind { name: "azure.managed_identity", glyph: "badge", vendor: "Managed-Identities" },
    Kind { name: "azure.monitor", glyph: "pulse", vendor: "Monitor" },
    Kind { name: "azure.mysql", glyph: "relational", vendor: "Azure-Database-MySQL-Server" },
    Kind { name: "azure.private_endpoint", glyph: "private_link", vendor: "Private-Endpoints" },
    Kind { name: "azure.public_ip", glyph: "ip_address", vendor: "Public-IP-Addresses" },
    Kind { name: "azure.recovery_vault", glyph: "backup", vendor: "Recovery-Services-Vaults" },
    Kind { name: "azure.resource_group", glyph: "folder_group", vendor: "Resource-Groups" },
    Kind { name: "azure.sql_database", glyph: "relational", vendor: "SQL-Database" },
    Kind { name: "azure.storage_account", glyph: "storage", vendor: "Storage-Accounts" },
    Kind { name: "azure.subnet", glyph: "subnet", vendor: "" },
    Kind { name: "azure.subscription", glyph: "subscription", vendor: "Subscriptions" },
    Kind { name: "azure.vnet", glyph: "network", vendor: "Virtual-Networks" },
    Kind { name: "azure.waf_policy", glyph: "waf", vendor: "Web-Application-Firewall-Policies" },
    Kind { name: "box", glyph: "", vendor: "" },
    Kind { name: "capability", glyph: "capability", vendor: "" },
    Kind { name: "compute", glyph: "server", vendor: "" },
    Kind { name: "constraint", glyph: "constraint", vendor: "" },
    Kind { name: "contract", glyph: "data_contract", vendor: "" },
    Kind { name: "control", glyph: "control", vendor: "" },
    Kind { name: "database", glyph: "database", vendor: "" },
    Kind { name: "dataset", glyph: "table", vendor: "" },
    Kind { name: "decision", glyph: "decision", vendor: "" },
    Kind { name: "firewall", glyph: "firewall", vendor: "" },
    Kind { name: "gateway", glyph: "gateway", vendor: "" },
    Kind { name: "goal", glyph: "goal", vendor: "" },
    Kind { name: "group", glyph: "", vendor: "" },
    Kind { name: "identity", glyph: "identity", vendor: "" },
    Kind { name: "interface", glyph: "api", vendor: "" },
    Kind { name: "job", glyph: "job", vendor: "" },
    Kind { name: "metric", glyph: "metric", vendor: "" },
    Kind { name: "monitor", glyph: "pulse", vendor: "" },
    Kind { name: "network", glyph: "network", vendor: "" },
    Kind { name: "person", glyph: "person", vendor: "" },
    Kind { name: "pipeline", glyph: "pipeline", vendor: "" },
    Kind { name: "policy", glyph: "policy", vendor: "" },
    Kind { name: "process", glyph: "process", vendor: "" },
    Kind { name: "product", glyph: "data_product", vendor: "" },
    Kind { name: "queue", glyph: "queue", vendor: "" },
    Kind { name: "report", glyph: "report", vendor: "" },
    Kind { name: "requirement", glyph: "requirement", vendor: "" },
    Kind { name: "resource_group", glyph: "folder_group", vendor: "" },
    Kind { name: "risk", glyph: "risk", vendor: "" },
    Kind { name: "role", glyph: "role", vendor: "" },
    Kind { name: "secret", glyph: "secret", vendor: "" },
    Kind { name: "service", glyph: "server", vendor: "" },
    Kind { name: "source", glyph: "source", vendor: "" },
    Kind { name: "storage", glyph: "storage", vendor: "" },
    Kind { name: "subnet", glyph: "subnet", vendor: "" },
    Kind { name: "subscription", glyph: "subscription", vendor: "" },
    Kind { name: "system", glyph: "server", vendor: "" },
    Kind { name: "team", glyph: "team", vendor: "" },
    Kind { name: "tenant", glyph: "cloud", vendor: "" },
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.binary_search_by(|k| k.name.cmp(name)).ok().map(|i| &KINDS[i])
}

pub const LAYERS: &[&str] = &["intent", "business", "application", "data", "platform", "governance"];

/// Cloud services are platform unless told otherwise.
pub fn layer_of(kind: &str) -> &'static str {
    match kind {
        "person" | "team" | "role" | "capability" | "process" => "business",
        "requirement" | "goal" | "constraint" | "decision" | "risk" => "intent",
        "dataset" | "pipeline" | "queue" | "database" | "metric" | "contract" | "product" => "data",
        "storage" | "secret" | "identity" | "network" | "subnet" | "gateway" | "firewall" | "monitor" | "tenant" | "subscription" | "resource_group" | "compute" => "platform",
        "policy" | "control" => "governance",
        _ if kind.contains('.') => "platform",
        _ => "application",
    }
}

/// A reader learns four lines and can read every drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Line {
    Request,
    Data,
    Access,
    Operations,
}

impl Line {
    pub const ALL: [Line; 4] = [Line::Request, Line::Data, Line::Access, Line::Operations];
    pub fn name(self) -> &'static str {
        ["Request", "Data", "Access", "Operations"][self as usize]
    }
    pub fn head(self) -> End {
        [End::Arrow, End::Arrow, End::Open, End::Hollow][self as usize]
    }
}

/// A line style as people write it.
pub fn line(name: &str) -> Option<Line> {
    Some(match name.to_ascii_lowercase().as_str() {
        "request" | "requests" => Line::Request,
        "data" => Line::Data,
        "access" => Line::Access,
        "operations" => Line::Operations,
        _ => return None,
    })
}
pub const LINES: &[&str] = &["requests", "data", "access", "operations"];
/// What the `lines` setting takes.
pub const LINE_WORDS: &[&str] = &["requests", "data", "access", "operations", "all"];

/// What follows a relation when it's traced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Follow {
    Request,
    /// Data lineage, from sources to reports.
    Data,
    /// From requirements down to the resources that meet them.
    Realisation,
    /// The path a connection takes between platforms.
    Network,
    Governance,
    Access,
    Operations,
}

pub struct Relation {
    pub name: &'static str,
    /// The same fact from the other end, as an expression asks for it.
    pub inverse: &'static str,
    pub line: Line,
    pub follow: Follow,
    /// Data moves against the arrow, as when a report reads a table.
    pub against: bool,
    /// Layers or kinds it can start and end at. Empty means any.
    pub from: &'static [&'static str],
    pub to: &'static [&'static str],
    /// Whether other ends get a warning. The older relations never did.
    pub tight: bool,
}

const HELD: &[&str] = &["data", "database", "storage", "source"];
const WANTED: &[&str] = &["requirement", "goal", "constraint"];

const fn rel(name: &'static str, inverse: &'static str, line: Line, follow: Follow, from: &'static [&'static str], to: &'static [&'static str]) -> Relation {
    let tight = matches!(follow, Follow::Realisation | Follow::Governance) || (matches!(follow, Follow::Access) && !to.is_empty());
    Relation { name, inverse, line, follow, against: false, from, to, tight }
}

/// Sorted by name.
pub const RELATIONS: &[Relation] = &[
    rel("", "", Line::Request, Follow::Request, &[], &[]),
    rel("access", "accessed_by", Line::Access, Follow::Access, &[], &[]),
    rel("addresses", "addressed_by", Line::Operations, Follow::Realisation, &[], &[]),
    rel("applies_to", "subject_to", Line::Operations, Follow::Realisation, WANTED, &[]),
    rel("authenticates", "authenticated_by", Line::Access, Follow::Access, &[], &[]),
    rel("calls", "called_by", Line::Request, Follow::Request, &["application"], &["application"]),
    rel("connects_to", "connected_from", Line::Request, Follow::Network, &["platform"], &["platform"]),
    rel("data", "fed_by", Line::Data, Follow::Data, &[], HELD),
    rel("deploys", "deployed_by", Line::Operations, Follow::Operations, &[], &[]),
    rel("derives", "derived_from", Line::Data, Follow::Data, &["dataset"], &["dataset"]),
    rel("governed_by", "governs", Line::Access, Follow::Governance, &[], &["policy"]),
    rel("grants", "granted_to", Line::Access, Follow::Access, &["role", "person", "team"], &["data", "platform", "database", "source"]),
    rel("logs_to", "logged_from", Line::Operations, Follow::Operations, &[], &[]),
    rel("member_of", "members", Line::Access, Follow::Access, &["person", "team", "role"], &["role"]),
    rel("monitors", "monitored_by", Line::Operations, Follow::Operations, &[], &[]),
    rel("operations", "operated_by", Line::Operations, Follow::Operations, &[], &[]),
    Relation { against: true, ..rel("reads", "read_by", Line::Data, Follow::Data, &[], HELD) },
    rel("realises", "realised_by", Line::Operations, Follow::Realisation, &["application"], &["capability"]),
    rel("runs_on", "hosts", Line::Operations, Follow::Realisation, &["application", "data"], &["platform"]),
    rel("satisfies", "satisfied_by", Line::Operations, Follow::Realisation, &[], WANTED),
    rel("serves", "served_by", Line::Data, Follow::Data, &["data", "database", "storage"], &["report", "person", "team", "metric", "product"]),
    rel("stored_in", "stores", Line::Operations, Follow::Realisation, &["application", "data"], &["platform"]),
    rel("writes", "written_by", Line::Data, Follow::Data, &[], HELD),
];

/// The line style of a relation.
pub fn relation(name: &str) -> Option<Line> {
    relation_named(name).map(|r| r.line)
}
pub fn relation_named(name: &str) -> Option<&'static Relation> {
    RELATIONS.iter().find(|r| r.name == name)
}
/// A relation by its name or its inverse, and whether that was the inverse.
pub fn relation_word(name: &str) -> Option<(&'static Relation, bool)> {
    let found = relation_named(name).map(|r| (r, false));
    found.or_else(|| RELATIONS.iter().find(|r| r.inverse == name).map(|r| (r, true))).filter(|_| !name.is_empty())
}

macro_rules! words {
    ($(#[$m:meta])* $name:ident { $($v:ident $s:literal),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { $($v),* }
        impl $name {
            pub const WORDS: &'static [&'static str] = &[$($s),*];
            pub fn read(s: &str) -> Option<Self> {
                match s { $($s => Some(Self::$v),)* _ => None }
            }
            pub fn word(self) -> &'static str {
                match self { $(Self::$v => $s),* }
            }
        }
    };
}

words! {
    /// What a line ends with.
    End { None "none", Arrow "arrow", Open "open", Hollow "hollow", Diamond "diamond", Circle "circle", Bar "bar", Many "many" }
}
words! {
    /// How many of one entity go with how many of another, read from left to
    /// right.
    Ratio { OneOne "one to one", OneMany "one to many", ManyOne "many to one", ManyMany "many to many" }
}
impl Ratio {
    /// Whether there can be many at the start, and at the end.
    pub fn ends(self) -> (bool, bool) {
        (matches!(self, Self::ManyOne | Self::ManyMany), matches!(self, Self::OneMany | Self::ManyMany))
    }
    /// The same fact read from the other end.
    pub fn back(self) -> Self {
        match self {
            Self::OneMany => Self::ManyOne,
            Self::ManyOne => Self::OneMany,
            x => x,
        }
    }
}
words! { Tone { Bronze "bronze", Silver "silver", Gold "gold", Good "good", Warn "warn", Bad "bad" } }
words! {
    /// `unconfirmed` is something nobody has checked yet.
    Status { Live "live", Planned "planned", Unconfirmed "unconfirmed" }
}
words! { Arrange { Grid "grid", Flow "flow" } }
words! { Direction { Right "right", Down "down" } }
words! { Look { Card "card", Bar "bar", Solid "solid", Outline "outline", Plain "plain", Tile "tile", Icon "icon" } }
words! { Shape { Box "box", Round "round", Cylinder "cylinder", Cut "cut", Fold "fold" } }
words! { Texture { None "none", Hatch "hatch", Crosshatch "crosshatch", Dots "dots", Lines "lines" } }
words! { Dash { Solid "solid", Dashed "dashed", Dotted "dotted", Long "long" } }
words! { View { Flow "flow", Layers "layers", Map "map", Board "board", Entities "entities", Matrix "matrix", Transit "transit", Meaning "meaning", Concepts "concepts" } }
words! { Labels { Inline "inline", Numbered "numbered" } }
words! {
    /// Where the legend goes.
    LegendAt { Bottom "bottom", Top "top", Left "left", Right "right", None "none" }
}
words! { Show { Columns "columns", Keys "keys", Formulas "formulas" } }

/// The best spelling suggestion within two edits. A short word is allowed one,
/// or two letters that swapped places, because half of it changed is another
/// word.
pub fn closest<'a>(s: &str, options: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let s = s.to_lowercase();
    let len = s.chars().count();
    if len > 100 {
        return None;
    }
    let sorted = |s: &str| {
        let mut all: Vec<char> = s.chars().collect();
        all.sort_unstable();
        all
    };
    let letters = sorted(&s);
    let far = |d: usize, o: &str| match len {
        _ if d == 0 => false,
        0 | 1 => true,
        2..=4 => d > 1 && sorted(o) != letters,
        _ => d > 2,
    };
    let near = options.into_iter().filter(|o| o.chars().count().abs_diff(len) < 3);
    let near = near.map(|o| (o.to_lowercase(), o)).map(|(low, o)| (distance(&s, &low), low, o));
    near.filter(|(d, low, _)| *d < 3 && !far(*d, low)).map(|(d, _, o)| (d, o)).min().map(|d| d.1.to_string())
}

/// The best suggestion from `n` names, while there's time to look. `hunts`
/// counts the names compared for one file.
pub(crate) fn near<'a>(hunts: &mut usize, name: &str, n: usize, all: impl Iterator<Item = &'a str>) -> Option<String> {
    *hunts += n;
    if *hunts > 500_000 { None } else { closest(name, all) }
}

/// Edits between two words. Anything from 3 up only means "too many".
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + usize::from(x != *y)));
        }
        if cur.iter().all(|&n| n > 2) {
            return 3;
        }
        prev = cur;
    }
    prev[b.len()]
}
