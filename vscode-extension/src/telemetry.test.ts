import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { buildPayload, recordScan, resetTelemetry, sendTelemetry, showTelemetryNotice } from './telemetry';

const fetchMock = jest.fn();
let optedIn: boolean | undefined;

beforeEach(() => {
  resetTelemetry();
  optedIn = true;
  (vscode.env as { isTelemetryEnabled: boolean }).isTelemetryEnabled = true;
  delete process.env.SANCTIFIER_TELEMETRY;
  delete process.env.SANCTIFIER_TELEMETRY_URL;
  (vscode.workspace.getConfiguration as jest.Mock).mockReturnValue({ get: () => optedIn });
  (vscode.window.showInformationMessage as jest.Mock).mockClear();
  fetchMock.mockReset().mockResolvedValue({ ok: true });
  global.fetch = fetchMock;
});

describe('telemetry', () => {
  it('sends only the documented fields', () => {
    recordScan(['S006', 'S001'], 1.6);
    recordScan(['S001'], 2);
    const payload = buildPayload();
    expect(Object.keys(payload).sort()).toEqual(['ci', 'client', 'duration_ms', 'os', 'rule_ids', 'tool_version']);
    expect(payload).toMatchObject({ client: 'vscode', ci: false, duration_ms: 4, rule_ids: ['S001', 'S006'] });

    const policy = fs.readFileSync(path.join(__dirname, '..', 'PRIVACY.md'), 'utf8');
    for (const field of Object.keys(payload)) {
      expect(policy).toContain(`\`${field}\``);
    }
  });

  it('sends one event when the user opted in', async () => {
    recordScan(['S001'], 5);
    await sendTelemetry();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(JSON.parse(fetchMock.mock.calls[0][1].body)).toEqual(buildPayload());
  });

  it.each([
    ['the setting is unset', () => { optedIn = undefined; }],
    ['the setting is off', () => { optedIn = false; }],
    ['VS Code telemetry is off', () => { (vscode.env as { isTelemetryEnabled: boolean }).isTelemetryEnabled = false; }],
    ['SANCTIFIER_TELEMETRY=0', () => { process.env.SANCTIFIER_TELEMETRY = '0'; }],
    ['nothing was scanned', () => { resetTelemetry(); }],
  ])('sends nothing when %s', async (_name, arrange) => {
    recordScan(['S001'], 5);
    arrange();
    await sendTelemetry();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('swallows network errors', async () => {
    fetchMock.mockRejectedValue(new Error('offline'));
    recordScan([], 1);
    await expect(sendTelemetry()).resolves.toBeUndefined();
  });

  it('shows the notice once', async () => {
    const seen = new Map<string, unknown>();
    const context = {
      globalState: { get: (k: string) => seen.get(k), update: async (k: string, v: unknown) => void seen.set(k, v) },
    } as unknown as vscode.ExtensionContext;
    await showTelemetryNotice(context);
    await showTelemetryNotice(context);
    expect(vscode.window.showInformationMessage).toHaveBeenCalledTimes(1);
  });
});
