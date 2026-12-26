package model

import "strings"

// Kind says how an element is drawn. Vendor is a file name fragment used to
// find the official icon in a pack the user has downloaded.
type Kind struct {
	Glyph  string
	Vendor string
}

// Layers from top to bottom, with the question each one answers.
var Layers = []struct{ ID, Label, Asks string }{
	{"business", "Business", "Who needs it"},
	{"application", "Application", "What does the work"},
	{"data", "Data", "What is known"},
	{"platform", "Platform", "What it runs on"},
	{"governance", "Governance", "What rules apply"},
}

var layerOf = map[string]string{
	"person": "business", "team": "business", "capability": "business", "requirement": "business",
	"dataset": "data", "pipeline": "data", "queue": "data", "database": "data", "metric": "data",
	"storage": "platform", "secret": "platform", "identity": "platform", "network": "platform", "subnet": "platform",
	"gateway": "platform", "firewall": "platform", "monitor": "platform", "tenant": "platform", "subscription": "platform",
	"resource_group": "platform", "compute": "platform", "policy": "governance", "control": "governance",
}

// LayerOf places a kind. Cloud services are platform unless told otherwise.
func LayerOf(kind string) string {
	if l := layerOf[kind]; l != "" {
		return l
	}
	if strings.Contains(kind, ".") {
		return "platform"
	}
	return "application"
}

var Kinds = map[string]Kind{
	"box": {}, "group": {},
	"person": {Glyph: "person"}, "team": {Glyph: "person"},
	"system": {Glyph: "server"}, "service": {Glyph: "server"}, "app": {Glyph: "window"},
	"database": {Glyph: "database"}, "storage": {Glyph: "storage"}, "queue": {Glyph: "queue"},
	"source": {Glyph: "source"}, "dataset": {Glyph: "table"}, "pipeline": {Glyph: "pipeline"},
	"report": {Glyph: "chart"}, "policy": {Glyph: "shield"}, "secret": {Glyph: "key"},
	"identity": {Glyph: "badge"}, "network": {Glyph: "network"}, "subnet": {Glyph: "network"},
	"gateway": {Glyph: "gateway"}, "firewall": {Glyph: "shield"}, "monitor": {Glyph: "pulse"},
	"tenant": {Glyph: "cloud"}, "subscription": {Glyph: "key"}, "resource_group": {Glyph: "folder"},
	"requirement": {Glyph: "check"}, "capability": {Glyph: "flag"}, "metric": {Glyph: "chart"},
	"compute": {Glyph: "server"}, "control": {Glyph: "check"},

	"azure.subscription":           {"key", "Subscriptions"},
	"azure.resource_group":         {"folder", "Resource-Groups"},
	"azure.vnet":                   {"network", "Virtual-Networks"},
	"azure.subnet":                 {"network", ""},
	"azure.app_service":            {"window", "App-Services"},
	"azure.app_gateway":            {"gateway", "Application-Gateways"},
	"azure.public_ip":              {"network", "Public-IP-Addresses"},
	"azure.private_endpoint":       {"network", "Private-Endpoints"},
	"azure.firewall":               {"shield", "Firewalls"},
	"azure.waf_policy":             {"shield", "Web-Application-Firewall-Policies"},
	"azure.bastion":                {"server", "Bastions"},
	"azure.dns_zone":               {"network", "DNS-Zones"},
	"azure.dns_resolver":           {"network", "DNS-Private-Resolver"},
	"azure.expressroute":           {"network", "ExpressRoute-Circuits"},
	"azure.storage_account":        {"storage", "Storage-Accounts"},
	"azure.mysql":                  {"database", "Azure-Database-MySQL-Server"},
	"azure.sql_database":           {"database", "SQL-Database"},
	"azure.key_vault":              {"key", "Key-Vaults"},
	"azure.managed_identity":       {"badge", "Managed-Identities"},
	"azure.entra_id":               {"badge", "Entra-ID-Protection"},
	"azure.monitor":                {"pulse", "Monitor"},
	"azure.log_analytics":          {"pulse", "Log-Analytics-Workspaces"},
	"azure.app_insights":           {"pulse", "Application-Insights"},
	"azure.defender":               {"shield", "Microsoft-Defender-for-Cloud"},
	"azure.recovery_vault":         {"storage", "Recovery-Services-Vaults"},
	"azure.communication_services": {"queue", "Azure-Communication-Services"},
	"azure.devops":                 {"pipeline", "Azure-DevOps"},
	"azure.databricks":             {"server", "Azure-Databricks"},
}

// Line is one of four edge styles. Every relation maps to one of them, so a
// reader only has to learn four lines across a whole document.
type Line string

const (
	Request    Line = "Request"
	Data       Line = "Data"
	Access     Line = "Access"
	Operations Line = "Operations"
)

var Relations = map[string]Line{
	"": Request, "calls": Request, "connects_to": Request,
	"data": Data, "reads": Data, "writes": Data, "derives": Data, "serves": Data,
	"access": Access, "grants": Access, "authenticates": Access,
	"operations": Operations, "monitors": Operations, "deploys": Operations, "logs_to": Operations,
}

// closest returns the best spelling suggestion within two edits.
func closest(s string, options []string) string {
	best, score := "", 3
	for _, o := range options {
		if d := distance(strings.ToLower(s), strings.ToLower(o)); d < score || (d == score && d < 3 && o < best) {
			best, score = o, d
		}
	}
	return best
}

func distance(a, b string) int {
	prev := make([]int, len(b)+1)
	for j := range prev {
		prev[j] = j
	}
	for i := 1; i <= len(a); i++ {
		cur := make([]int, len(b)+1)
		cur[0] = i
		for j := 1; j <= len(b); j++ {
			c := 1
			if a[i-1] == b[j-1] {
				c = 0
			}
			cur[j] = min(prev[j]+1, cur[j-1]+1, prev[j-1]+c)
		}
		prev = cur
	}
	return prev[len(b)]
}
