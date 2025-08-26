use std::path::Path;
use rusqlite::{Connection, Result, Row, params_from_iter};
use http;
use reqwest;
use std::io::Write;
use tokio::sync::mpsc;

#[derive(Default, Clone)]
struct UrlAndID {
    url: String,
    id: i32,
    status: http::StatusCode,
}

struct ColumnInfo {
    id: i32,         // column id
    name: String,     // column name
    data_type: String, // declared type
    not_null: bool,   // whether it's NOT NULL
    default_value: Option<String>, // default value if any
    is_pk: bool,      // whether it's part of the primary key
}

fn get_cols(conn: &Connection, table: &str) -> Result<Vec<ColumnInfo>> {
    let sql = format!("PRAGMA table_info({})", table);
    let mut query = conn.prepare(&sql)?;
    let cols = query.query_map([], |row| {
        Ok(ColumnInfo {
            id: row.get(0)?,
            name: row.get(1)?,
            data_type: row.get(2)?,
            not_null: row.get::<_, i32>(3)? != 0,
            default_value: row.get(4)?,
            is_pk: row.get::<_, i32>(5)? != 0,
        })
    })?
    .collect::<Result<Vec<ColumnInfo>, _>>()?;

    Ok(cols)
}

fn list_tables(conn: &Connection) -> Result<Vec<String>> {
    let mut query = conn.prepare("SELECT name FROM sqlite_master WHERE type='table'")?;
    let tables = query.query_map([], |row| row.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok(tables)
}

fn list_bookmarks_fk(conn: &Connection, table_name: &str, col_name: &str) -> Result<Vec<i32>> {
    let query: String = format!("SELECT {} FROM {} WHERE {} is not NULL", col_name, table_name, col_name);
    let mut stmt = conn.prepare(&query)?;
    let bookmarks = stmt.query_map([], |row| row.get(0))?.collect::<Result<Vec<i32>, _>>()?;
    Ok(bookmarks)
}

fn placeholders(len: usize) -> String {
    (0..len).map(|_| "?").collect::<Vec<_>>().join(", ")
}

fn get_urls_from_fk(conn: &Connection, bookmarks_fk: &Vec<i32>) 
    -> Result<Vec<UrlAndID>> {

    /*let sql = format!("SELECT {} FROM {} WHERE {} IN ({})", col_name, table_name, col_name, placeholders(bookmarks_fk.len()));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(bookmarks_fk.iter().copied()), |row| row.get(0))?.collect::<Result<Vec<String>, _>>()?;*/

    /*let placeholders = placeholders(bookmarks_fk.len());
    let params: Vec<&dyn rusqlite::ToSql> = bookmarks_fk.iter().map(|fk| fk as &dyn rusqlite::ToSql).collect();

    let sql = format!("SELECT {} FROM {} WHERE {} IN rarray(?1);", col_name, table_name, col_name);
    let mut stmt = conn.prepare(&sql)?;

    let rows = stmt.query_map(params, |row| row.get(0))?;*/

    let sql = format!("SELECT url, id FROM moz_places WHERE id IN ({})", placeholders(bookmarks_fk.len()));
    let params: Vec<&dyn rusqlite::ToSql> = bookmarks_fk.iter().map(|fk| fk as &dyn rusqlite::ToSql).collect();
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<UrlAndID> = stmt.query_map(params.as_slice(), 
                                             |row| 
                                             Ok(UrlAndID {url:      row.get(0).unwrap(), 
                                                          id:       row.get(1).unwrap(),
                                                          status:   http::StatusCode::OK}))?
                                             .collect::<Result<Vec<_>, _>>()?;

    Ok(rows)
}

fn get_links() -> Vec<UrlAndID> {
    let bookmarks_db = Path::new(r"C:\Users\Kontin\AppData\Roaming\Mozilla\Firefox\Profiles\w58vf50x.default-release");
    let db_name = Path::new(r"places.sqlite");

    let conn = Connection::open(bookmarks_db.join(db_name)).unwrap();

    let bookmarks_fk = list_bookmarks_fk(&conn, "moz_bookmarks", "fk").unwrap();

    get_urls_from_fk(&conn, &bookmarks_fk).unwrap()
}

fn check_404(urls: &mut Vec<UrlAndID>) {
    let len_urls = urls.len();
    println!("Checking links. Total number of links to check: {}", len_urls);
    for (i, url) in urls.iter_mut().enumerate() {
        print!("\r Checking link {}/{}...", i, len_urls);
        std::io::stdout().flush();
        url.status = reqwest::blocking::get(url.url.clone()).unwrap().status();
    }
}

fn main() -> Result<()> {
    println!("Hello, world!");

    let mut urls: Vec<UrlAndID> = get_links();
    check_404(&mut urls);

    for url in urls.iter() {
        if url.status == http::status::StatusCode::NOT_FOUND {
            println!("{}: {}", url.url, url.status);
        }
    }

    Ok(())
}
