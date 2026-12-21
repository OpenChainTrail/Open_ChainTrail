// A seat belt for an AI agent's terminal (GitHub Copilot CLI's preToolUse hook, ADR-0097): it refuses
// a few commands that no agent should run here. It is not the guard: the rules on `main` and the
// repository's secret scanning are. On anything it does not understand it lets the call through.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const KEY = "CT_(?:ALCHEMY|INFURA|TRONGRID|TRONSCAN|BLOCKSTREAM)[A-Z_]*";

/** Commands refused, each with the words the agent is told. */
const COMMANDS = [
  [/\bgit\b[^|;&\n]*\bpush\b[^|;&\n]*(?:\s-f\b|\s--force|\s\+\S)/, "A force-push is not allowed (AGENTS.md)."],
  [/\bgit\b[^|;&\n]*\bpush\b[^|;&\n]*[\s:](?:refs\/heads\/)?main(?:\s|$)/, "Nobody pushes to main: open a pull request (AGENTS.md)."],
  [/\bgh\s+pr\s+merge\b/, "An agent does not merge from the terminal (AGENTS.md)."],
  [/\bgh\s+(?:workflow\s+run|release\s)/, "The gate and releases are started by the owner (AGENTS.md)."],
  [/\bgh\s+secret\b/, "Repository secrets are the owner's."],
  [new RegExp(`(?:\\$\\{?|\\$env:|%)${KEY}|\\b${KEY}\\s*=`), "API keys are not set or read here: work offline (AGENTS.md)."],
  [/--ignored\b/, "Tests marked #[ignore] call live services: an agent without keys works offline (AGENTS.md)."],
];

/** Files not read or written: key files and the app's own settings, which hold the user's keys. */
const FILES = [
  [/(?:^|[\\/\s"'=])\.env(?:\.[\w.-]+)?(?:$|[\s"'])/, "A .env file may hold keys: it is not read or written here."],
  [/org\.chaintrail\.desktop[\\/][^\s"']*settings\.json/i, "The app's settings file holds the user's keys."],
];

/** The reason a tool call is refused, or null. */
export function refusal(toolName, toolArgs) {
  let args = toolArgs;
  if (typeof args === "string") {
    try {
      args = JSON.parse(args);
    } catch {
      args = { command: args };
    }
  }
  const text = typeof args === "object" && args !== null ? Object.values(args).filter((v) => typeof v === "string").join("\n") : "";
  const shell = toolName === "bash" || toolName === "powershell";
  for (const [pattern, reason] of [...(shell ? COMMANDS : []), ...FILES]) {
    if (pattern.test(text)) return reason;
  }
  return null;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const call = JSON.parse(readFileSync(0, "utf8"));
    const reason = refusal(call.toolName ?? call.tool_name, call.toolArgs ?? call.tool_input);
    if (reason) process.stdout.write(JSON.stringify({ permissionDecision: "deny", permissionDecisionReason: reason }));
  } catch {
    // Unreadable input: say nothing, and the normal permission flow decides.
  }
}
