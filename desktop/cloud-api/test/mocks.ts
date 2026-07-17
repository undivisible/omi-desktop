// Test helpers: in-memory mocks for D1, R2, and KV bindings.
// These allow unit tests to run under Bun without Cloudflare Workers.

type Row = Record<string, unknown>;

type WhereCondition = {
  col: string;
  op: string;
  paramIndex: number; // -1 if literal
  literal: unknown; // used when paramIndex === -1
};

// --- In-memory D1 mock ---

export class MockD1Statement {
  private sql: string;
  private params: unknown[] = [];
  private db: MockD1Database;

  constructor(db: MockD1Database, sql: string) {
    this.db = db;
    this.sql = sql;
  }

  bind(...params: unknown[]): MockD1Statement {
    this.params = params;
    return this;
  }

  async run(): Promise<{ success: boolean; meta: Record<string, unknown> }> {
    this.db.execute(this.sql, this.params);
    return { success: true, meta: { changes: 1 } };
  }

  async first<T = Row>(): Promise<T | null> {
    const rows = this.db.query(this.sql, this.params);
    return (rows[0] as T) ?? null;
  }

  async all<T = Row>(): Promise<{ results: T[]; success: boolean }> {
    const rows = this.db.query(this.sql, this.params);
    return { results: rows as T[], success: true };
  }
}

export class MockD1Database {
  // Tables stored as arrays of row objects.
  tables: Map<string, Row[]> = new Map();
  // FTS index: maps uid → array of { rowid, id, label, node_type }
  fts: Map<string, Array<{ rowid: number; id: string; label: string; node_type: string }>> = new Map();
  private rowidCounter: Map<string, number> = new Map();

  prepare(sql: string): MockD1Statement {
    return new MockD1Statement(this, sql);
  }

  batch(statements: MockD1Statement[]): Promise<{ success: boolean; meta: Record<string, unknown> }[]> {
    return Promise.all(statements.map((s) => s.run()));
  }

  exec(_sql: string): Promise<{ success: boolean; meta: Record<string, unknown> }> {
    return Promise.resolve({ success: true, meta: {} });
  }

  withSession(_first: unknown): MockD1Database {
    return this;
  }

  async dump(): Promise<string> {
    return "";
  }

  // Simple SQL execution — handles INSERT, UPDATE, DELETE, SELECT, CREATE.
  execute(sql: string, params: unknown[]): void {
    const normalized = sql.trim().replace(/\s+/g, " ");

    if (normalized.toUpperCase().startsWith("CREATE")) {
      return; // no-op for CREATE TABLE/INDEX/TRIGGER/VIRTUAL TABLE
    }

    if (normalized.toUpperCase().startsWith("INSERT")) {
      this.executeInsert(normalized, params);
      return;
    }

    if (normalized.toUpperCase().startsWith("UPDATE")) {
      this.executeUpdate(normalized, params);
      return;
    }

    if (normalized.toUpperCase().startsWith("DELETE")) {
      this.executeDelete(normalized, params);
      return;
    }
  }

  query(sql: string, params: unknown[]): Row[] {
    const normalized = sql.trim().replace(/\s+/g, " ");
    if (normalized.toUpperCase().startsWith("SELECT")) {
      return this.executeSelect(normalized, params);
    }
    return [];
  }

  private getTable(name: string): Row[] {
    if (!this.tables.has(name)) {
      this.tables.set(name, []);
    }
    return this.tables.get(name)!;
  }

  private nextRowid(table: string): number {
    const current = this.rowidCounter.get(table) ?? 0;
    const next = current + 1;
    this.rowidCounter.set(table, next);
    return next;
  }

  private parseInsert(sql: string): { table: string; columns: string[]; conflictUpdate?: string[]; valuesClause: string } {
    // INSERT INTO table (col1, col2, ...) VALUES (...)
    const tableMatch = sql.match(/INSERT\s+(OR\s+IGNORE\s+)?INTO\s+(\w+)\s*\(([^)]+)\)\s*VALUES\s*\(([^)]+)\)/i);
    if (!tableMatch) return { table: "", columns: [], valuesClause: "" };
    const table = tableMatch[2];
    const columns = tableMatch[3].split(",").map((c) => c.trim());
    const valuesClause = tableMatch[4];
    // Check for ON CONFLICT DO UPDATE
    const conflictMatch = sql.match(/ON\s+CONFLICT\s*\([^)]+\)\s*DO\s+UPDATE\s+SET\s+(.+?)(?:\s*WHERE|$)/i);
    const conflictUpdate = conflictMatch ? conflictMatch[1].split(",").map((c) => c.trim()) : undefined;
    return { table, columns, conflictUpdate, valuesClause };
  }

  // Parse a single value from the VALUES clause — handles ?N params, quoted strings, numbers.
  private parseValue(token: string, params: unknown[]): unknown {
    const trimmed = token.trim();
    // Parameter: ?N
    const paramMatch = trimmed.match(/^\?(\d+)$/);
    if (paramMatch) return params[Number(paramMatch[1]) - 1];
    // Quoted string: '...' (handle escaped quotes)
    const strMatch = trimmed.match(/^'(.*)'$/);
    if (strMatch) return strMatch[1].replace(/''/g, "'");
    // Number
    if (/^-?\d+(\.\d+)?$/.test(trimmed)) return Number(trimmed);
    // Boolean-ish
    if (trimmed.toUpperCase() === "TRUE") return 1;
    if (trimmed.toUpperCase() === "FALSE") return 0;
    if (trimmed.toUpperCase() === "NULL") return null;
    return trimmed;
  }

  // Split VALUES clause by commas, respecting quoted strings.
  private splitValues(clause: string): string[] {
    const result: string[] = [];
    let current = "";
    let inQuote = false;
    for (let i = 0; i < clause.length; i++) {
      const ch = clause[i];
      if (ch === "'") {
        inQuote = !inQuote;
        current += ch;
      } else if (ch === "," && !inQuote) {
        result.push(current);
        current = "";
      } else {
        current += ch;
      }
    }
    if (current.trim()) result.push(current);
    return result;
  }

  private executeInsert(sql: string, params: unknown[]): void {
    const { table, columns, conflictUpdate, valuesClause } = this.parseInsert(sql);
    if (!table) return;

    const rows = this.getTable(table);
    const row: Row = {};
    const valueTokens = this.splitValues(valuesClause);
    columns.forEach((col, i) => {
      row[col] = this.parseValue(valueTokens[i] ?? "", params);
    });

    // Determine conflict target (primary key).
    const pkCols = this.getPrimaryKey(table);
    if (pkCols.length > 0 && conflictUpdate) {
      const existing = rows.find((r) =>
        pkCols.every((pk) => String(r[pk]) === String(row[pk])),
      );
      if (existing) {
        // Apply conflict update — update columns that appear in the SET clause.
        for (const col of columns) {
          if (conflictUpdate.some((u) => u.toLowerCase().includes(col.toLowerCase()))) {
            existing[col] = row[col];
          }
        }
        // Also handle "excluded.col" references — just update from the new row.
        return;
      }
    }

    // Check for OR IGNORE — skip if PK already exists.
    if (sql.toUpperCase().includes("OR IGNORE") && pkCols.length > 0) {
      const exists = rows.some((r) =>
        pkCols.every((pk) => String(r[pk]) === String(row[pk])),
      );
      if (exists) return;
    }

    // Assign rowid.
    row._rowid = this.nextRowid(table);

    rows.push(row);

    // Update FTS index for kg_nodes.
    if (table === "kg_nodes") {
      this.updateFtsInsert(row);
    }
  }

  private updateFtsInsert(row: Row): void {
    const uid = String(row.uid);
    if (!this.fts.has(uid)) this.fts.set(uid, []);
    const entries = this.fts.get(uid)!;
    const existing = entries.find((e) => e.id === String(row.id));
    if (existing) {
      existing.label = String(row.label);
      existing.node_type = String(row.node_type);
    } else {
      entries.push({
        rowid: Number(row._rowid ?? 0),
        id: String(row.id),
        label: String(row.label),
        node_type: String(row.node_type),
      });
    }
  }

  private getPrimaryKey(table: string): string[] {
    switch (table) {
      case "users": return ["uid"];
      case "kg_nodes": return ["uid", "id"];
      case "kg_edges": return ["uid", "id"];
      case "user_subscriptions": return ["uid"];
      case "user_trials": return ["uid"];
      case "apps": return ["id"];
      case "user_apps": return ["uid", "app_id"];
      case "user_payments": return ["uid"];
      case "sync_jobs": return ["id"];
      case "desktop_releases": return ["id"];
      case "speech_profiles": return ["uid"];
      case "location_memories": return ["id"];
      case "geocode_cache": return ["geohash"];
      default: return [];
    }
  }

  private executeUpdate(sql: string, params: unknown[]): void {
    // UPDATE table SET col1 = ?1, col2 = ?2 WHERE col = ?3
    const match = sql.match(/UPDATE\s+(\w+)\s+SET\s+(.+?)\s+WHERE\s+(.+)/i);
    if (!match) return;
    const [, table, setClause, whereClause] = match;
    const rows = this.getTable(table);
    const setCols = this.parseSetClause(setClause);
    const whereCols = this.parseWhereClause(whereClause);

    for (const row of rows) {
      if (this.matchesWhere(row, whereCols, params, setCols.length)) {
        setCols.forEach((col, i) => {
          row[col] = params[i];
        });
      }
    }
  }

  private parseSetClause(clause: string): string[] {
    // Extract column names from "col1 = ?1, col2 = excluded.col2, ..."
    return clause
      .split(",")
      .map((part) => {
        const m = part.trim().match(/^(\w+)\s*=/);
        return m ? m[1] : "";
      })
      .filter((c) => c);
  }

  private parseWhereClause(clause: string): WhereCondition[] {
    // Parse "col = ?N AND col2 = 'literal' AND col3 = 123"
    const conditions: WhereCondition[] = [];
    const parts = clause.split(/\s+AND\s+/i);
    for (const part of parts) {
      // Parameterized: col = ?N
      const paramMatch = part.trim().match(/(\w+)\s*(=|!=|<=|>=|<|>)\s*\?(\d+)/);
      if (paramMatch) {
        conditions.push({ col: paramMatch[1], op: paramMatch[2], paramIndex: Number(paramMatch[3]) - 1, literal: undefined });
        continue;
      }
      // Literal string: col = 'value'
      const strMatch = part.trim().match(/(\w+)\s*(=|!=|<=|>=|<|>)\s*'(.*)'/);
      if (strMatch) {
        conditions.push({ col: strMatch[1], op: strMatch[2], paramIndex: -1, literal: strMatch[3] });
        continue;
      }
      // Literal number: col = 123
      const numMatch = part.trim().match(/(\w+)\s*(=|!=|<=|>=|<|>)\s*(-?\d+(?:\.\d+)?)/);
      if (numMatch) {
        conditions.push({ col: numMatch[1], op: numMatch[2], paramIndex: -1, literal: Number(numMatch[3]) });
        continue;
      }
    }
    return conditions;
  }

  private matchesWhere(
    row: Row,
    whereCols: WhereCondition[],
    params: unknown[],
    paramOffset: number,
  ): boolean {
    return whereCols.every(({ col, op, paramIndex, literal }) => {
      const expected = paramIndex >= 0 ? params[paramOffset + paramIndex] : literal;
      const actual = row[col];
      switch (op) {
        case "=": return String(actual) === String(expected);
        case "!=": return String(actual) !== String(expected);
        case "<": return Number(actual) < Number(expected);
        case ">": return Number(actual) > Number(expected);
        case "<=": return Number(actual) <= Number(expected);
        case ">=": return Number(actual) >= Number(expected);
        default: return false;
      }
    });
  }

  private executeDelete(sql: string, params: unknown[]): void {
    const match = sql.match(/DELETE\s+FROM\s+(\w+)\s+WHERE\s+(.+)/i);
    if (!match) return;
    const [, table, whereClause] = match;
    const rows = this.getTable(table);
    const whereCols = this.parseWhereClause(whereClause);
    const remaining = rows.filter((row) => !this.matchesWhere(row, whereCols, params, 0));
    this.tables.set(table, remaining);
  }

  private executeSelect(sql: string, params: unknown[]): Row[] {
    // Handle FTS5 MATCH queries over kg_nodes_fts.
    if (sql.includes("kg_nodes_fts") && sql.toUpperCase().includes("MATCH")) {
      return this.executeFtsSelect(sql, params);
    }

    // Handle various SELECT patterns.
    // SELECT ... FROM table WHERE col = ?N [ORDER BY ...] [LIMIT ?N OFFSET ?N]
    const countMatch = sql.match(/SELECT\s+COUNT\(\*\)\s+as\s+count\s+FROM\s+(\w+)(?:\s+WHERE\s+(.+))?/i);
    if (countMatch) {
      const [, table, whereClause] = countMatch;
      let rows = this.getTable(table);
      if (whereClause) {
        const whereCols = this.parseWhereClause(whereClause);
        rows = rows.filter((row) => this.matchesWhere(row, whereCols, params, 0));
      }
      return [{ count: rows.length }];
    }

    // SELECT col1, col2, ... FROM table WHERE ... [GROUP BY ...] [ORDER BY ...] [LIMIT ... OFFSET ...]
    const selectMatch = sql.match(/SELECT\s+(.+?)\s+FROM\s+(\w+)(?:\s+WHERE\s+(.+?))?(?:\s+GROUP\s+BY\s+(.+?))?(?:\s+ORDER\s+BY\s+(.+?))?(?:\s+LIMIT\s+(\d+|\?\d+))?(?:\s+OFFSET\s+(\d+|\?\d+))?$/i);
    if (selectMatch) {
      const [, selectCols, table, whereClause, groupBy, orderBy, limit, offset] = selectMatch;
      let rows = this.getTable(table).map((r) => ({ ...r }));

      if (whereClause) {
        const whereCols = this.parseWhereClause(whereClause);
        rows = rows.filter((row) => this.matchesWhere(row, whereCols, params, 0));
      }

      // GROUP BY with aggregate functions (MAX, SUM, MIN, COUNT, AVG).
      if (groupBy) {
        rows = this.applyGroupBy(rows, selectCols, groupBy);
      }

      // ORDER BY — handle multiple comma-separated columns.
      if (orderBy) {
        const orderParts = orderBy.split(",").map((p) => p.trim().split(/\s+/));
        rows.sort((a, b) => {
          for (const [col, dir] of orderParts) {
            const desc = dir?.toUpperCase() === "DESC" ? -1 : 1;
            const av = a[col];
            const bv = b[col];
            if (typeof av === "number" && typeof bv === "number") {
              if (av !== bv) return (av - bv) * desc;
            } else {
              const cmp = String(av).localeCompare(String(bv));
              if (cmp !== 0) return cmp * desc;
            }
          }
          return 0;
        });
      }

      // LIMIT / OFFSET
      let limitNum = Infinity;
      let offsetNum = 0;
      if (limit) {
        limitNum = limit.startsWith("?") ? Number(params[Number(limit.slice(1)) - 1]) : Number(limit);
      }
      if (offset) {
        offsetNum = offset.startsWith("?") ? Number(params[Number(offset.slice(1)) - 1]) : Number(offset);
      }
      rows = rows.slice(offsetNum, offsetNum + limitNum);

      // Project columns (skip if GROUP BY already projected via aggregates).
      if (!groupBy && selectCols.trim() !== "*") {
        const cols = selectCols.split(",").map((c) => c.trim().split(/\s+as\s+/i)[0]);
        rows = rows.map((r) => {
          const projected: Row = {};
          for (const col of cols) {
            const cleanCol = col.replace(/^.*\./, "");
            if (cleanCol in r) projected[cleanCol] = r[cleanCol];
          }
          return projected;
        });
      }

      return rows;
    }

    return [];
  }

  // Parse a SELECT column list into per-column specs (expr, alias, aggregate).
  private parseSelectColumns(
    selectCols: string,
  ): Array<{ expr: string; alias: string; agg: string | null; aggCol: string }> {
    const specs: Array<{ expr: string; alias: string; agg: string | null; aggCol: string }> = [];
    // Split by commas, respecting parentheses (for aggregate function calls).
    const parts: string[] = [];
    let current = "";
    let depth = 0;
    for (const ch of selectCols) {
      if (ch === "(") depth++;
      if (ch === ")") depth--;
      if (ch === "," && depth === 0) {
        parts.push(current);
        current = "";
      } else {
        current += ch;
      }
    }
    if (current.trim()) parts.push(current);

    for (const part of parts) {
      const trimmed = part.trim();
      const asMatch = trimmed.match(/^(.+?)\s+as\s+(\w+)$/i);
      const expr = asMatch ? asMatch[1].trim() : trimmed;
      const alias = asMatch ? asMatch[2] : trimmed.replace(/^.*\./, "");
      const aggMatch = expr.match(/^(MAX|MIN|SUM|COUNT|AVG)\s*\(\s*(\*|[^)]+)\s*\)$/i);
      if (aggMatch) {
        specs.push({ expr, alias, agg: aggMatch[1].toUpperCase(), aggCol: aggMatch[2].trim() });
      } else {
        specs.push({ expr, alias, agg: null, aggCol: "" });
      }
    }
    return specs;
  }

  // Apply GROUP BY with aggregate functions over a set of rows.
  private applyGroupBy(rows: Row[], selectCols: string, groupBy: string): Row[] {
    const groupCols = groupBy.split(",").map((c) => c.trim());
    const colSpecs = this.parseSelectColumns(selectCols);

    const groups = new Map<string, Row[]>();
    for (const row of rows) {
      const key = groupCols.map((c) => String(row[c])).join("\0");
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key)!.push(row);
    }

    const result: Row[] = [];
    for (const groupRows of groups.values()) {
      const projected: Row = {};
      for (const spec of colSpecs) {
        if (spec.agg === null) {
          projected[spec.alias] = groupRows[0][spec.expr];
        } else if (spec.agg === "MAX") {
          projected[spec.alias] = Math.max(...groupRows.map((r) => Number(r[spec.aggCol] ?? 0)));
        } else if (spec.agg === "MIN") {
          projected[spec.alias] = Math.min(...groupRows.map((r) => Number(r[spec.aggCol] ?? 0)));
        } else if (spec.agg === "SUM") {
          projected[spec.alias] = groupRows.reduce((sum, r) => sum + Number(r[spec.aggCol] ?? 0), 0);
        } else if (spec.agg === "COUNT") {
          projected[spec.alias] = groupRows.length;
        } else if (spec.agg === "AVG") {
          projected[spec.alias] = groupRows.reduce((sum, r) => sum + Number(r[spec.aggCol] ?? 0), 0) / groupRows.length;
        } else {
          projected[spec.alias] = groupRows[0][spec.aggCol];
        }
      }
      result.push(projected);
    }
    return result;
  }

  // Handle FTS5 MATCH queries — simple substring search over the FTS index.
  private executeFtsSelect(sql: string, params: unknown[]): Row[] {
    // Extract the MATCH query parameter and uid.
    const matchParamMatch = sql.match(/MATCH\s*\?(\d+)/i);
    const uidMatch = sql.match(/n\.uid\s*=\s*\?(\d+)/i);
    const limitMatch = sql.match(/LIMIT\s*\?(\d+)/i);
    if (!matchParamMatch) return [];

    const query = String(params[Number(matchParamMatch[1]) - 1] ?? "").toLowerCase();
    const uid = uidMatch ? String(params[Number(uidMatch[1]) - 1]) : undefined;
    const limit = limitMatch ? Number(params[Number(limitMatch[1]) - 1]) : 50;

    // Search the FTS index for matching nodes.
    const entries = uid ? (this.fts.get(uid) ?? []) : Array.from(this.fts.values()).flat();
    const hits = entries.filter((e) => {
      return e.label.toLowerCase().includes(query) || e.node_type.toLowerCase().includes(query);
    });

    // Map to the expected result shape: { id, label, node_type, score }
    return hits.slice(0, limit).map((e) => ({
      id: e.id,
      label: e.label,
      node_type: e.node_type,
      score: -1.0, // bm25 score (negative is better in FTS5)
    }));
  }

  // Seed the database with schema + initial data.
  seed(): void {
    this.tables.clear();
    this.fts.clear();
    this.rowidCounter.clear();
  }
}

// --- In-memory R2 mock ---

export class MockR2Bucket {
  objects: Map<string, { data: ArrayBuffer; contentType: string; metadata: Record<string, string> }> = new Map();

  async put(
    key: string,
    data: ArrayBuffer | ReadableStream,
    opts?: { customMetadata?: Record<string, string>; httpMetadata?: { contentType?: string } },
  ): Promise<void> {
    const buf = data instanceof ArrayBuffer ? data : await new Response(data).arrayBuffer();
    this.objects.set(key, {
      data: buf,
      contentType: opts?.httpMetadata?.contentType ?? "application/octet-stream",
      metadata: opts?.customMetadata ?? {},
    });
  }

  async get(key: string): Promise<{ body: ArrayBuffer; contentType: string } | null> {
    const obj = this.objects.get(key);
    if (!obj) return null;
    return { body: obj.data, contentType: obj.contentType };
  }

  async delete(keys: string | string[]): Promise<void> {
    const arr = Array.isArray(keys) ? keys : [keys];
    for (const k of arr) this.objects.delete(k);
  }
}

// --- In-memory KV mock ---

export class MockKVNamespace {
  store: Map<string, { value: string; expirationTtl?: number }> = new Map();

  async get(key: string): Promise<string | null> {
    const entry = this.store.get(key);
    return entry?.value ?? null;
  }

  async put(key: string, value: string, opts?: { expirationTtl?: number }): Promise<void> {
    this.store.set(key, { value, expirationTtl: opts?.expirationTtl });
  }

  async delete(key: string): Promise<void> {
    this.store.delete(key);
  }
}

// --- Factory: create mock bindings ---

export function createMockBindings(): {
  DB: MockD1Database;
  BUCKET: MockR2Bucket;
  KV: MockKVNamespace;
  FIREBASE_PROJECT_ID: string;
  OPENAI_API_KEY?: string;
  OPENAI_BASE_URL?: string;
  STRIPE_SECRET_KEY?: string;
} {
  return {
    DB: new MockD1Database(),
    BUCKET: new MockR2Bucket(),
    KV: new MockKVNamespace(),
    FIREBASE_PROJECT_ID: "test-project",
  };
}
