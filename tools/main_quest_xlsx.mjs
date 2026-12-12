import fs from "node:fs/promises";
import path from "node:path";
import { Workbook, SpreadsheetFile } from "@oai/artifact-tool";

const root = process.argv[2];
if (!root) throw new Error("Usage: node main_quest_xlsx.mjs <repository>");
const directory = path.join(root, "docs/research/main-quest-lv1-76");
const qa = path.join(root, "qa/verify-main-quest-lv1-76-20261212");
const load = async name => JSON.parse(await fs.readFile(path.join(directory, name + ".json"), "utf8"));
const quests = (await load("MASTER_QUEST_CATALOG")).records;
const steps = (await load("QUEST_STEPS")).records;
const sources = (await load("SOURCE_EVIDENCE")).records;
const wb = Workbook.create();
const sheets = [
  {
    name: "Quest IDs",
    title: "ATFarm - Quest ID thuc / Resource 10384",
    note: "PARTIAL. Cap mo khoa va dieu kien server chua xac minh. UNKNOWN khong phai so 0.",
    headers: ["Quest ID", "Chuoi", "Noi dung", "Loai", "Level mo", "NPC / diem den", "Map candidates", "Xac minh", "Pham vi bang chung", "Nguon"],
    rows: quests.map(q => [
      q.quest_id, q.name_vi, q.description, q.quest_type, q.min_level ?? "UNKNOWN",
      q.action_points.map(a => a.label).join("; "),
      [...new Set(q.action_points.flatMap(a => a.locations.map(l => `${l.map_id} ${l.map_name}`)))].join("; "),
      q.verification, q.verification_scope, q.evidence_ids.join("; "),
    ]),
  },
  {
    name: "UI Steps",
    title: "ATFarm - Cac buoc huong dan UI",
    note: "UI Task ID khac Quest ID thuc. KTask la so sanh bang, khong phai nguong hoan tat.",
    headers: ["UI Task ID", "Step", "Noi dung", "Chuoi", "Level trong text", "KTask var", "Equals any", "Xac minh", "Quest ID binding", "Nguon"],
    rows: steps.map(s => [s.ui_task_id, s.step_id, s.description, s.branch_id, s.min_level ?? "UNKNOWN",
      s.ktask.var_id, s.ktask.equals_any.join("; "), s.verification, "UNKNOWN", s.evidence_ids.join("; ")]),
  },
  {
    name: "Evidence",
    title: "ATFarm - Nguon va gioi han xac minh",
    note: "VERIFIED_RESOURCE chi xac nhan noi dung luu trong resource. Khong dong nghia gameplay PASS.",
    headers: ["Source ID", "Loai nguon", "Dinh vi", "Xac minh", "Pham vi ket luan", "SHA-256"],
    rows: sources.map(s => [s.source_id, s.kind, s.locator, s.verification, s.claim_scope, s.sha256 ?? "UNKNOWN"]),
  },
];
for (let i = 0; i < sheets.length; i++) {
  const data = sheets[i];
  const sheet = wb.worksheets.add(data.name);
  const columns = data.headers.length, end = String.fromCharCode(64 + columns), bottom = data.rows.length + 4;
  sheet.showGridLines = false;
  sheet.getRange(`A1:${end}${bottom}`).format.font.name = "Arial";
  sheet.getRange(`A1:${end}${bottom}`).format.font.size = 11;
  sheet.getRange("A1").values = [[data.title]];
  sheet.getRange(`A1:${end}1`).merge();
  sheet.getRange(`A1:${end}1`).format.fill = "#146F73";
  sheet.getRange(`A1:${end}1`).format.font.color = "#FFFFFF";
  sheet.getRange(`A1:${end}1`).format.font.bold = true;
  sheet.getRange(`A1:${end}1`).format.font.size = 16;
  sheet.getRange(`A1:${end}1`).format.rowHeight = 36;
  sheet.getRange(`A2:${end}2`).merge();
  sheet.getRange("A2").values = [[data.note]];
  sheet.getRange(`A2:${end}2`).format.font.color = "#79510A";
  sheet.getRange(`A2:${end}2`).format.fill = "#FFF5D8";
  sheet.getRange(`A2:${end}2`).format.rowHeight = 32;
  sheet.getRange(`A4:${end}${bottom}`).values = [data.headers, ...data.rows];
  sheet.getRange(`A4:${end}4`).format.fill = "#DCECEB";
  sheet.getRange(`A4:${end}4`).format.font.bold = true;
  sheet.getRange(`A4:${end}${bottom}`).format.wrapText = true;
  sheet.getRange(`A4:${end}${bottom}`).format.verticalAlignment = "top";
  sheet.getRange(`A5:${end}${bottom}`).format.rowHeight = i < 2 ? 74 : 100;
  sheet.getRange(`A:${end}`).format.columnWidth = 22;
  sheet.getRange("C:C").format.columnWidth = i < 2 ? 76 : 65;
  sheet.getRange("A:A").format.columnWidth = i < 2 ? 16 : 32;
  sheet.getRange("E:E").format.columnWidth = i < 2 ? 18 : 75;
  if (i < 2) {
    sheet.getRange("F:F").format.columnWidth = 34;
    sheet.getRange("G:G").format.columnWidth = 60;
    sheet.getRange("H:H").format.columnWidth = 28;
    sheet.getRange("I:I").format.columnWidth = 38;
    sheet.getRange("J:J").format.columnWidth = 36;
  }
  sheet.freezePanes.freezeRows(4);
  const table = sheet.tables.add(`A4:${end}${bottom}`, true, `ResearchTable${i}`);
  table.style = "TableStyleMedium2";
  table.showFilterButton = true;
  sheet.getRange(`A4:${end}4`).format.fill = "#146F73";
  sheet.getRange(`A4:${end}4`).format.font.color = "#FFFFFF";
  sheet.getRange(`A5:${end}${bottom}`).format.autofitRows();
}
wb.recalculate();
await fs.mkdir(path.join(qa, "screenshots"), { recursive: true });
const checks = [];
for (const sheet of sheets) {
  const inspect = await wb.inspect({ kind: "region", sheetId: sheet.name, range: "A4:F8", maxChars: 2000, tableMaxRows: 5, tableMaxCols: 6 });
  checks.push({ sheet: sheet.name, inspection: inspect.ndjson });
  const image = await wb.render({ sheetName: sheet.name, range: `A1:${String.fromCharCode(64+sheet.headers.length)}8`, scale: 1, format: "png" });
  await fs.writeFile(path.join(qa, "screenshots", `xlsx-${sheet.name.replaceAll(" ", "-")}.png`),
    new Uint8Array(await image.arrayBuffer()));
}
const output = await SpreadsheetFile.exportXlsx(wb);
await output.save(path.join(directory, "QUEST_LIST.xlsx"));
await fs.writeFile(path.join(qa, "xlsx-validation.json"), JSON.stringify({
  authoring: "@oai/artifact-tool", rows: sheets.map(s => ({ sheet: s.name, records: s.rows.length })),
  checks, native_excel_application_test: "NOT_PERFORMED",
}, null, 2));
console.log(JSON.stringify({ workbook: "QUEST_LIST.xlsx", records: sheets.map(s => [s.name, s.rows.length]) }));
