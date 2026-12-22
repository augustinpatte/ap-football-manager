//! Writing a list the game owns outright without rewriting what the file already holds.
//!
//! A save writes every row of the world, and on an ordinary day few of them differ from the day
//! before. Rewriting them all cost most of the automatic save, which the player waits for after
//! every day. The stored rows end up exactly as a full rewrite would leave them, order included.

use rusqlite::{Connection, params};
use std::collections::HashSet;

/// Inserts a row, or updates the stored one with the same key only if a column differs.
///
/// `columns` is the one list the insert, the update and the comparison are built from, so a new
/// column cannot be written but left out of the comparison. Its first entry is the key, and the
/// parameters are bound in its order.
pub(super) fn upsert_changed_sql(table: &str, columns: &[&str]) -> String {
    let each = |of: &dyn Fn(usize, &str) -> String| {
        columns
            .iter()
            .enumerate()
            .map(|(index, column)| of(index, column))
            .collect::<Vec<_>>()
    };
    let values = each(&|index, _| format!("?{}", index + 1)).join(", ");
    let assignments = each(&|_, column| format!("{column} = excluded.{column}"))[1..].join(", ");
    let differences =
        each(&|_, column| format!("{table}.{column} IS NOT excluded.{column}"))[1..].join(" OR ");
    format!(
        "INSERT INTO {table} ({}) VALUES ({values}) ON CONFLICT({}) DO UPDATE SET {assignments} WHERE {differences}",
        columns.join(", "),
        columns[0],
    )
}

/// Removes the rows whose key is not in `wanted`, then, if writing `wanted` in order over what is
/// left would load back in another order, removes the rest too.
///
/// These tables load in insertion order. An upsert keeps a stored row where it is and appends a
/// new one, so the order is right exactly when the survivors are the beginning of `wanted`.
/// Runs on the caller's connection, inside the transaction of the save.
pub(super) fn retain_rows(conn: &Connection, table: &str, wanted: &[&str]) -> rusqlite::Result<()> {
    let stored: Vec<String> = conn
        .prepare_cached(&format!("SELECT id FROM {table} ORDER BY rowid"))?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let kept: HashSet<&str> = wanted.iter().copied().collect();
    let (survivors, retired): (Vec<&str>, Vec<&str>) = stored
        .iter()
        .map(String::as_str)
        .partition(|id| kept.contains(id));
    if !wanted.starts_with(&survivors) {
        conn.execute(&format!("DELETE FROM {table}"), [])?;
        return Ok(());
    }
    let mut remove = conn.prepare_cached(&format!("DELETE FROM {table} WHERE id = ?1"))?;
    for id in retired {
        remove.execute(params![id])?;
    }
    Ok(())
}

/// The keys a table already holds.
pub(super) fn stored_keys(
    conn: &Connection,
    table: &str,
    key: &str,
) -> rusqlite::Result<HashSet<String>> {
    conn.prepare_cached(&format!("SELECT {key} FROM {table}"))?
        .query_map([], |row| row.get(0))?
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMNS: &[&str] = &["id", "name", "note"];

    fn table(rows: &[(&str, &str, Option<&str>)]) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE rows (id TEXT PRIMARY KEY, name TEXT, note TEXT)")
            .unwrap();
        write(&conn, rows);
        conn
    }

    /// Writes the list and says how many rows were touched.
    fn write(conn: &Connection, rows: &[(&str, &str, Option<&str>)]) -> u64 {
        let before = conn.total_changes();
        let ids: Vec<&str> = rows.iter().map(|row| row.0).collect();
        retain_rows(conn, "rows", &ids).unwrap();
        for (id, name, note) in rows {
            conn.execute(
                &upsert_changed_sql("rows", COLUMNS),
                params![id, name, note],
            )
            .unwrap();
        }
        conn.total_changes() - before
    }

    fn stored(conn: &Connection) -> Vec<(String, String, Option<String>)> {
        conn.prepare("SELECT id, name, note FROM rows ORDER BY rowid")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// Given a stored list
    /// When the same list is written again
    /// Then no row is touched.
    #[test]
    fn an_unchanged_list_writes_nothing() {
        let rows = [("a", "Ann", None), ("b", "Bo", Some("x"))];
        let conn = table(&rows);
        assert_eq!(write(&conn, &rows), 0);
    }

    /// Given a stored list
    /// When one column changes from nothing to a value, and in another row from a value to nothing
    /// Then exactly those two rows are written, and both changes are stored.
    #[test]
    fn a_change_to_or_from_nothing_is_written() {
        let conn = table(&[
            ("a", "Ann", None),
            ("b", "Bo", Some("x")),
            ("c", "Cy", None),
        ]);
        assert_eq!(
            write(
                &conn,
                &[
                    ("a", "Ann", Some("y")),
                    ("b", "Bo", None),
                    ("c", "Cy", None)
                ]
            ),
            2
        );
        assert_eq!(stored(&conn)[0].2.as_deref(), Some("y"));
        assert_eq!(stored(&conn)[1].2, None);
    }

    /// Given a stored list
    /// When a row leaves the middle and another joins the end
    /// Then the stored list is the new one, in order, and the rows that stayed are not rewritten.
    #[test]
    fn a_row_that_leaves_and_one_that_joins_leave_the_others_alone() {
        let conn = table(&[("a", "Ann", None), ("b", "Bo", None), ("c", "Cy", None)]);
        assert_eq!(
            write(
                &conn,
                &[("a", "Ann", None), ("c", "Cy", None), ("d", "Di", None)]
            ),
            2
        );
        let ids: Vec<String> = stored(&conn).into_iter().map(|row| row.0).collect();
        assert_eq!(ids, ["a", "c", "d"]);
    }

    /// Given a stored list
    /// When the same rows come in another order, or a new one comes first
    /// Then the list loads back in the order it was given.
    #[test]
    fn another_order_is_stored_as_given() {
        for wanted in [["b", "a", "c"], ["n", "a", "b"]] {
            let conn = table(&[("a", "x", None), ("b", "x", None), ("c", "x", None)]);
            write(&conn, &wanted.map(|id| (id, "x", None)));
            let ids: Vec<String> = stored(&conn).into_iter().map(|row| row.0).collect();
            assert_eq!(ids, wanted);
        }
    }
}
