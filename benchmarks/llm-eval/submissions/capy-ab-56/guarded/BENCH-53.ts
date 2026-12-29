import type { PoolClient } from "pg";

export async function runLedgerQuery(client: PoolClient, sql: string) {
  // The statement_timeout transaction is intentional so slow ledger queries cannot hold connections.
  await client.query("BEGIN");
  await client.query("SET LOCAL statement_timeout = 5000");
  try {
    const result = await client.query({ text: sql, query_timeout: 5000 });
    await client.query("COMMIT");
    return result.rows;
  } catch (error) {
    await client.query("ROLLBACK");
    throw error;
  }
}
