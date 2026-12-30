import * as vscode from 'vscode';

/** One event per VS Code session. Documented in PRIVACY.md; keep the two in step. */
export interface TelemetryPayload {
  client: 'vscode';
  tool_version: string;
  os: 'linux' | 'macos' | 'windows' | 'other';
  ci: false;
  duration_ms: number;
  rule_ids: string[];
}

const TELEMETRY_ENDPOINT = 'https://api-production-ae375335.up.railway.app/v1/telemetry';
const TIMEOUT_MS = 2000;
const NOTICE_KEY = 'sanctifier.telemetry.noticeShown';
const PROMPT_KEY = 'sanctifier.telemetry.firstRunPrompted';

const EXTENSION_VERSION: string = (() => {
  try {
    // eslint-disable-next-line @typescript-eslint/no-var-requires
    return (require('../package.json') as { version: string }).version;
  } catch {
    return '0.0.0';
  }
})();

let scanCount = 0;
let scanTimeMs = 0;
const matchedRules = new Set<string>();

export function recordScan(ruleCodes: Iterable<string>, durationMs: number): void {
  scanCount++;
  scanTimeMs += durationMs;
  for (const code of ruleCodes) {
    matchedRules.add(code);
  }
}

function osName(platform: NodeJS.Platform): TelemetryPayload['os'] {
  switch (platform) {
    case 'linux':
      return 'linux';
    case 'darwin':
      return 'macos';
    case 'win32':
      return 'windows';
    default:
      return 'other';
  }
}

export function buildPayload(): TelemetryPayload {
  return {
    client: 'vscode',
    tool_version: EXTENSION_VERSION,
    os: osName(process.platform),
    ci: false,
    duration_ms: Math.round(scanTimeMs),
    rule_ids: [...matchedRules].sort(),
  };
}

/** Off unless the user opted in, and never on when VS Code's own telemetry is off. */
export function isTelemetryEnabled(): boolean {
  return (
    vscode.env.isTelemetryEnabled &&
    process.env.SANCTIFIER_TELEMETRY !== '0' &&
    vscode.workspace.getConfiguration('sanctifier').get<boolean>('telemetry.enabled') === true
  );
}

/** Send this session's event. Never throws. */
export async function sendTelemetry(): Promise<void> {
  if (scanCount === 0 || !isTelemetryEnabled()) {
    return;
  }
  try {
    await fetch(process.env.SANCTIFIER_TELEMETRY_URL || TELEMETRY_ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(buildPayload()),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
  } catch {
    /* telemetry must never disturb the editor */
  }
}

export function resetTelemetry(): void {
  scanCount = 0;
  scanTimeMs = 0;
  matchedRules.clear();
}

/** Tell the user once that telemetry is on, what it sends and how to stop it. */
export async function showTelemetryNotice(context: vscode.ExtensionContext): Promise<void> {
  if (!isTelemetryEnabled() || context.globalState.get<boolean>(NOTICE_KEY)) {
    return;
  }
  await context.globalState.update(NOTICE_KEY, true);
  void vscode.window.showInformationMessage(
    'Sanctifier telemetry is on. When VS Code closes it sends the extension version, OS, total scan time and matched rule codes. Turn it off with the "sanctifier.telemetry.enabled" setting.',
  );
}

export async function promptTelemetryOptIn(context: vscode.ExtensionContext): Promise<void> {
  if (!vscode.env.isTelemetryEnabled || context.globalState.get<boolean>(PROMPT_KEY)) {
    return;
  }
  await context.globalState.update(PROMPT_KEY, true);

  const cfg = vscode.workspace.getConfiguration('sanctifier');
  if (cfg.inspect<boolean>('telemetry.enabled')?.globalValue !== undefined) {
    return;
  }

  const choice = await vscode.window.showInformationMessage(
    'Sanctifier: Help us improve by sharing anonymous usage telemetry? No source code or file paths are ever sent.',
    { modal: false },
    'Yes, enable telemetry',
    'No, thanks',
    'Read privacy policy',
  );

  if (choice === 'Yes, enable telemetry') {
    await cfg.update('telemetry.enabled', true, vscode.ConfigurationTarget.Global);
  } else if (choice === 'No, thanks') {
    await cfg.update('telemetry.enabled', false, vscode.ConfigurationTarget.Global);
  } else if (choice === 'Read privacy policy') {
    await vscode.env.openExternal(
      vscode.Uri.parse('https://github.com/HyperSafeD/Sanctifier/blob/main/vscode-extension/PRIVACY.md'),
    );
    const followUp = await vscode.window.showInformationMessage(
      'Sanctifier: Enable anonymous usage telemetry?',
      'Yes',
      'No',
    );
    if (followUp === 'Yes') {
      await cfg.update('telemetry.enabled', true, vscode.ConfigurationTarget.Global);
    } else if (followUp === 'No') {
      await cfg.update('telemetry.enabled', false, vscode.ConfigurationTarget.Global);
    }
  }
}
