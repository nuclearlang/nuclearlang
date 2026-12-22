//! The tables of a database as data: what the entities ask for, what the migrations of a project made, the steps
//! from one to the other and the SQL of each step on each database.

use super::db::Flavor;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Column {
    pub name: String,
    /// The type as Nuclear writes it: `int`, `string`, `boolean`, `double`, `DateTime`, `bigint`, `bigdouble`.
    pub ty: String,
    /// The most characters of a `string`.
    pub length: i64,
    /// The digits of a `bigdouble`, and how many of them are decimals.
    pub precision: i64,
    pub scale: i64,
    pub nullable: bool,
    pub unique: bool,
    /// The default as Nuclear writes it: `false`, `2`, `"pending"`.
    pub default: Option<String>,
    pub primary: bool,
    /// The database gives the key.
    pub generated: bool,
    /// `@created`, `@updated`: required, with the database's clock as its default.
    pub clock: bool,
    /// The name of its unique when it is not `uq_<table>_<column>`: a renamed one keeps the name it had.
    pub constraint: String,
}

/// A column that points to a row of another table.
#[derive(Clone, PartialEq, Debug)]
pub struct Key {
    pub column: String,
    pub table: String,
    pub target: String,
    pub on_delete: Option<String>,
    /// Its name when it is not `fk_<table>_<column>`: a renamed one keeps the name it had.
    pub name: String,
}

impl Key {
    /// The same key, whatever its name.
    fn same(&self, other: &Key) -> bool {
        (&self.column, &self.table, &self.target, &self.on_delete)
            == (&other.column, &other.table, &other.target, &other.on_delete)
    }
}

/// The name of a column's unique.
fn unique_name(table: &str, c: &Column) -> String {
    if c.constraint.is_empty() { format!("uq_{table}_{}", c.name) } else { c.constraint.clone() }
}

/// The name of a foreign key.
fn key_name(table: &str, k: &Key) -> String {
    if k.name.is_empty() { format!("fk_{table}_{}", k.column) } else { k.name.clone() }
}

impl Table {
    /// Before a rename: every unique and foreign key that `only` names (all of them without it) keeps its name.
    fn keep_names(&mut self, only: Option<&str>) {
        let table = self.name.clone();
        for c in self.columns.iter_mut().filter(|c| c.unique && only.is_none_or(|o| o == c.name)) {
            c.constraint = unique_name(&table, c);
        }
        for k in self.keys.iter_mut().filter(|k| only.is_none_or(|o| o == k.column)) {
            k.name = key_name(&table, k);
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub keys: Vec<Key>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Schema {
    pub tables: Vec<Table>,
}

/// One step of a migration.
#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    CreateTable(Table),
    DropTable(String),
    AddColumn(String, Column),
    DropColumn(String, String),
    /// The column of that name becomes this one.
    ChangeColumn(String, Column),
    RenameTable(String, String),
    RenameColumn(String, String, String),
    AddKey(String, Key),
    DropKey(String, String),
}

impl Schema {
    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|t| t.name == name)
    }

    fn table_mut(&mut self, name: &str) -> Result<&mut Table, String> {
        self.tables.iter_mut().find(|t| t.name == name).ok_or(format!("there is no table {name}"))
    }

    /// Does a step to the tables.
    pub fn apply(&mut self, step: &Step) -> Result<(), String> {
        match step {
            Step::CreateTable(table) => match self.table(&table.name) {
                Some(_) => return Err(format!("the table {} is already there", table.name)),
                None => self.tables.push(table.clone()),
            },
            Step::DropTable(name) => {
                self.table_mut(name)?;
                self.tables.retain(|t| t.name != *name);
            }
            Step::AddColumn(table, column) => self.table_mut(table)?.columns.push(column.clone()),
            Step::DropColumn(table, name) => {
                let table = self.table_mut(table)?;
                table.columns.retain(|c| c.name != *name);
                table.keys.retain(|k| k.column != *name);
            }
            Step::ChangeColumn(table, column) => {
                let found = self.table_mut(table)?.columns.iter_mut().find(|c| c.name == column.name);
                let found = found.ok_or(format!("{table} has no column {}", column.name))?;
                let constraint = std::mem::take(&mut found.constraint);
                *found = Column { constraint, ..column.clone() };
            }
            Step::RenameTable(old, new) => {
                let renamed = self.table_mut(old)?;
                renamed.keep_names(None);
                renamed.name = new.clone();
                // the keys that point there follow it
                for key in self.tables.iter_mut().flat_map(|t| t.keys.iter_mut()).filter(|k| k.table == *old) {
                    key.table = new.clone();
                }
            }
            Step::RenameColumn(table, old, new) => {
                let renamed = self.table_mut(table)?;
                renamed.keep_names(Some(old));
                for column in renamed.columns.iter_mut().filter(|c| c.name == *old) {
                    column.name = new.clone();
                }
                for key in renamed.keys.iter_mut().filter(|k| k.column == *old) {
                    key.column = new.clone();
                }
                let pointing = self.tables.iter_mut().flat_map(|t| t.keys.iter_mut());
                for key in pointing.filter(|k| k.table == *table && k.target == *old) {
                    key.target = new.clone();
                }
            }
            Step::AddKey(table, key) => self.table_mut(table)?.keys.push(key.clone()),
            Step::DropKey(table, column) => self.table_mut(table)?.keys.retain(|k| k.column != *column),
        }
        Ok(())
    }
}

// ---------- SQL ----------

/// The type of a column on each database (the backend's reference, §2.1).
pub fn sql_type(c: &Column, flavor: Flavor) -> String {
    use Flavor::*;
    match (c.ty.as_str(), flavor) {
        // a VARCHAR while it holds that many characters of any alphabet, then the text type that does
        ("string", Postgres) if c.length > 10_485_760 => "TEXT".to_string(),
        ("string", MySql) if c.length > 4_194_303 => "LONGTEXT".to_string(),
        ("string", MySql) if c.length > 16_383 => "MEDIUMTEXT".to_string(),
        ("string", _) => format!("VARCHAR({})", c.length),
        ("boolean", _) => "BOOLEAN".to_string(),
        ("double", Sqlite) => "FLOAT".to_string(),
        ("double", Postgres) => "DOUBLE PRECISION".to_string(),
        ("double", MySql) => "DOUBLE".to_string(),
        ("DateTime", Postgres) => "TIMESTAMP WITH TIME ZONE".to_string(),
        ("DateTime", _) => "DATETIME(6)".to_string(),
        ("bigint", Sqlite) => "EXACT TEXT".to_string(),
        ("bigint", _) => "BIGINT".to_string(),
        ("bigdouble", Sqlite) => format!("EXACT TEXT({},{})", c.precision, c.scale),
        ("bigdouble", Postgres) => format!("NUMERIC({}, {})", c.precision, c.scale),
        ("bigdouble", MySql) => format!("DECIMAL({}, {})", c.precision, c.scale),
        _ => "INTEGER".to_string(),
    }
}

/// A default as SQL writes it.
fn sql_default(c: &Column, flavor: Flavor) -> Option<String> {
    if c.clock {
        return Some(if flavor == Flavor::MySql { "CURRENT_TIMESTAMP(6)" } else { "CURRENT_TIMESTAMP" }.to_string());
    }
    let text = c.default.as_deref()?;
    Some(match (text, flavor) {
        ("true" | "false", Flavor::Postgres) => text.to_string(),
        ("true", _) => "1".to_string(),
        ("false", _) => "0".to_string(),
        _ => match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
            Some(inner) => format!("'{}'", inner.replace('\'', "''")),
            None => text.to_string(),
        },
    })
}

/// A column as a table declares it; `alone`: it is the table's whole key.
fn column_sql(c: &Column, flavor: Flavor, alone: bool) -> String {
    let mut line = format!("\"{}\" {}", c.name, sql_type(c, flavor));
    if c.primary && alone {
        return match (c.generated && c.ty == "int", flavor) {
            (true, Flavor::Sqlite) => format!("{line} PRIMARY KEY AUTOINCREMENT"),
            (true, Flavor::Postgres) => format!("\"{}\" SERIAL PRIMARY KEY", c.name),
            (true, Flavor::MySql) => format!("{line} PRIMARY KEY AUTO_INCREMENT"),
            (false, _) => format!("{line} PRIMARY KEY"),
        };
    }
    if !c.nullable {
        line.push_str(" NOT NULL");
    }
    if let Some(default) = sql_default(c, flavor) {
        line.push_str(&format!(" DEFAULT {default}"));
    }
    line
}

fn unique_sql(table: &str, c: &Column) -> String {
    format!("CONSTRAINT \"{}\" UNIQUE(\"{}\")", unique_name(table, c), c.name)
}

fn key_sql(table: &str, key: &Key) -> String {
    let mut line = format!(
        "CONSTRAINT \"{}\" FOREIGN KEY(\"{}\") REFERENCES \"{}\"(\"{}\")",
        key_name(table, key),
        key.column,
        key.table,
        key.target
    );
    if let Some(rule) = &key.on_delete {
        line.push_str(&format!(" ON DELETE {}", rule.to_uppercase()));
    }
    line
}

/// The statement that creates a table, named `name` (its constraints keep the table's own name).
pub fn create(table: &Table, name: &str, flavor: Flavor, if_missing: bool) -> String {
    let primaries = table.columns.iter().filter(|c| c.primary).count();
    let mut lines: Vec<String> = table.columns.iter().map(|c| column_sql(c, flavor, primaries == 1)).collect();
    if primaries > 1 {
        let names: Vec<String> =
            table.columns.iter().filter(|c| c.primary).map(|c| format!("\"{}\"", c.name)).collect();
        lines.push(format!("PRIMARY KEY({})", names.join(", ")));
    }
    lines.extend(table.columns.iter().filter(|c| c.unique && !c.primary).map(|c| unique_sql(&table.name, c)));
    lines.extend(table.keys.iter().map(|k| key_sql(&table.name, k)));
    let guard = if if_missing { "IF NOT EXISTS " } else { "" };
    format!("CREATE TABLE {guard}\"{name}\" ({})", lines.join(", "))
}

/// SQLite changes a table by making it again: the new one, the rows copied, the old one dropped.
fn rebuild(before: &Table, after: &Table) -> Vec<String> {
    let both = |c: &&Column| before.columns.iter().any(|b| b.name == c.name);
    let kept: Vec<String> = after.columns.iter().filter(both).map(|c| format!("\"{}\"", c.name)).collect();
    // an exact column whose decimals changed: its values are rounded to them, and one too long stops the change
    let read: Vec<String> = after
        .columns
        .iter()
        .filter(both)
        .map(|c| match before.columns.iter().find(|b| b.name == c.name) {
            Some(b)
                if c.ty == "bigdouble"
                    && (b.ty.as_str(), b.precision, b.scale) != ("bigdouble", c.precision, c.scale) =>
            {
                format!("exact_fit(\"{}\", {}, {})", c.name, c.precision, c.scale)
            }
            _ => format!("\"{}\"", c.name),
        })
        .collect();
    let (old, new) = (&before.name, format!("{}__new", after.name));
    let mut out = vec![create(after, &new, Flavor::Sqlite, false)];
    if !kept.is_empty() {
        out.push(format!("INSERT INTO \"{new}\" ({}) SELECT {} FROM \"{old}\"", kept.join(", "), read.join(", ")));
    }
    out.push(format!("DROP TABLE \"{old}\""));
    out.push(format!("ALTER TABLE \"{new}\" RENAME TO \"{}\"", after.name));
    out
}

/// The statements of one step: `before` are the tables as the step finds them, `after` as it leaves them.
pub fn sql(step: &Step, before: &Schema, after: &Schema, flavor: Flavor) -> Result<Vec<String>, String> {
    let table_of =
        |schema: &'_ Schema, name: &str| schema.table(name).cloned().ok_or(format!("there is no table {name}"));
    let lite = flavor == Flavor::Sqlite;
    // SQLite adds a plain column in place; a unique one, and every other change, makes the table again
    let again = match step {
        Step::AddColumn(table, column) if column.unique => Some(table),
        Step::DropColumn(table, _)
        | Step::ChangeColumn(table, _)
        | Step::AddKey(table, _)
        | Step::DropKey(table, _) => Some(table),
        _ => None,
    };
    if let (true, Some(table)) = (lite, again) {
        return Ok(rebuild(&table_of(before, table)?, &table_of(after, table)?));
    }
    Ok(match step {
        Step::CreateTable(table) => vec![create(table, &table.name, flavor, false)],
        Step::DropTable(name) => vec![format!("DROP TABLE \"{name}\"")],
        Step::RenameTable(old, new) => vec![format!("ALTER TABLE \"{old}\" RENAME TO \"{new}\"")],
        Step::RenameColumn(table, old, new) => {
            vec![format!("ALTER TABLE \"{table}\" RENAME COLUMN \"{old}\" TO \"{new}\"")]
        }
        Step::AddColumn(table, column) => {
            let mut out = vec![format!("ALTER TABLE \"{table}\" ADD COLUMN {}", column_sql(column, flavor, false))];
            if column.unique {
                out.push(format!("ALTER TABLE \"{table}\" ADD {}", unique_sql(table, column)));
            }
            out
        }
        Step::DropColumn(table, name) => {
            let was = table_of(before, table)?;
            let mut out = Vec::new();
            if was.keys.iter().any(|k| k.column == *name) {
                out.extend(sql(&Step::DropKey(table.clone(), name.clone()), before, after, flavor)?);
            }
            out.push(format!("ALTER TABLE \"{table}\" DROP COLUMN \"{name}\""));
            out
        }
        Step::ChangeColumn(table, column) => {
            let was = table_of(before, table)?;
            let old = was
                .columns
                .iter()
                .find(|c| c.name == column.name)
                .ok_or(format!("{table} has no column {}", column.name))?;
            let name = &column.name;
            let mut out = Vec::new();
            if old.unique && !column.unique {
                out.push(match flavor {
                    Flavor::MySql => format!("ALTER TABLE \"{table}\" DROP INDEX \"{}\"", unique_name(table, old)),
                    _ => format!("ALTER TABLE \"{table}\" DROP CONSTRAINT \"{}\"", unique_name(table, old)),
                });
            }
            if flavor == Flavor::MySql {
                out.push(format!("ALTER TABLE \"{table}\" MODIFY COLUMN {}", column_sql(column, flavor, false)));
            } else {
                let alter = format!("ALTER TABLE \"{table}\" ALTER COLUMN \"{name}\"");
                let ty = sql_type(column, flavor);
                if sql_type(old, flavor) != ty {
                    out.push(format!("{alter} TYPE {ty} USING \"{name}\"::{ty}"));
                }
                if old.nullable != column.nullable {
                    out.push(format!("{alter} {} NOT NULL", if column.nullable { "DROP" } else { "SET" }));
                }
                match sql_default(column, flavor) {
                    Some(default) => out.push(format!("{alter} SET DEFAULT {default}")),
                    None if sql_default(old, flavor).is_some() => out.push(format!("{alter} DROP DEFAULT")),
                    None => {}
                }
            }
            if !old.unique && column.unique {
                out.push(format!(
                    "ALTER TABLE \"{table}\" ADD {}",
                    unique_sql(table, &Column { constraint: old.constraint.clone(), ..column.clone() })
                ));
            }
            out
        }
        Step::AddKey(table, key) => vec![format!("ALTER TABLE \"{table}\" ADD {}", key_sql(table, key))],
        Step::DropKey(table, column) => {
            let was = table_of(before, table)?;
            let key =
                was.keys.iter().find(|k| k.column == *column).ok_or(format!("{table}.{column} has no foreign key"))?;
            let word = if flavor == Flavor::MySql { "FOREIGN KEY" } else { "CONSTRAINT" };
            vec![format!("ALTER TABLE \"{table}\" DROP {word} \"{}\"", key_name(table, key))]
        }
    })
}

// ---------- from one schema to another ----------

/// A rename told to `make`: a table (`shops=stores`) or a column (`shops.name=title`), with the old names.
#[derive(Clone, PartialEq, Debug)]
pub enum Rename {
    Table(String, String),
    Column(String, String, String),
}

/// The steps that take `old` (what the migrations made) to `new` (what the entities ask for), and what to warn of.
pub fn steps(old: &Schema, new: &Schema, renames: &[Rename]) -> Result<(Vec<Step>, Vec<String>), String> {
    let (mut out, mut warnings) = (Vec::new(), Vec::new());
    let mut now = old.clone();
    let do_step = |now: &mut Schema, out: &mut Vec<Step>, step: Step| now.apply(&step).map(|_| out.push(step));
    // a column of a table renamed in the same command is named by the table's old name
    let renamed_table = |name: &str| {
        renames.iter().find_map(|r| match r {
            Rename::Table(was, becomes) if was == name => Some(becomes.clone()),
            _ => None,
        })
    };
    for rename in renames {
        if let Rename::Table(was, becomes) = rename {
            if old.table(was).is_none() {
                return Err(format!("cannot rename {was}: the migrations have no table {was}"));
            }
            if new.table(was).is_some() {
                return Err(format!("cannot rename {was}: the entities still have the table {was}"));
            }
            if new.table(becomes).is_none() {
                return Err(format!("cannot rename {was} to {becomes}: the entities have no table {becomes}"));
            }
            if old.table(becomes).is_some() {
                return Err(format!(
                    "cannot rename {was} to {becomes}: the migrations already have the table {becomes}"
                ));
            }
            do_step(&mut now, &mut out, Step::RenameTable(was.clone(), becomes.clone()))?;
        }
    }
    for rename in renames {
        if let Rename::Column(table, was, becomes) = rename {
            let has = |schema: &Schema, table: &str, column: &str| {
                schema.table(table).is_some_and(|t| t.columns.iter().any(|c| c.name == column))
            };
            let named = renamed_table(table).unwrap_or(table.clone());
            if !has(old, table, was) {
                return Err(format!("cannot rename {table}.{was}: the migrations have no column {table}.{was}"));
            }
            if has(new, &named, was) {
                return Err(format!("cannot rename {table}.{was}: the entities still have the column {named}.{was}"));
            }
            if !has(new, &named, becomes) {
                return Err(format!(
                    "cannot rename {table}.{was} to {becomes}: the entities have no column {named}.{becomes}"
                ));
            }
            if has(old, table, becomes) {
                return Err(format!(
                    "cannot rename {table}.{was} to {becomes}: the migrations already have the column {table}.{becomes}"
                ));
            }
            do_step(&mut now, &mut out, Step::RenameColumn(named, was.clone(), becomes.clone()))?;
        }
    }
    // the keys that go away, before the columns and the tables they need
    for table in now.tables.clone() {
        let wanted = new.table(&table.name);
        for key in &table.keys {
            if wanted
                .is_some_and(|w| !w.keys.iter().any(|k| k.same(key)) && w.columns.iter().any(|c| c.name == key.column))
            {
                do_step(&mut now, &mut out, Step::DropKey(table.name.clone(), key.column.clone()))?;
            }
        }
    }
    for table in &new.tables {
        if now.table(&table.name).is_none() {
            do_step(&mut now, &mut out, Step::CreateTable(table.clone()))?;
        }
    }
    for table in &new.tables {
        let Some(was) = now.table(&table.name).cloned() else { continue };
        let key = |t: &Table| {
            t.columns
                .iter()
                .filter(|c| c.primary)
                .map(|c| (c.name.clone(), c.ty.clone(), c.generated))
                .collect::<Vec<_>>()
        };
        if key(&was) != key(table) {
            return Err(format!("the key of {} changed: a migration does not change the key of a table", table.name));
        }
        for column in &was.columns {
            if !table.columns.iter().any(|c| c.name == column.name) {
                warnings.push(format!(
                    "the column {}.{} is dropped and its data is lost (a renamed column: --rename {}.{}=<new name>)",
                    table.name, column.name, table.name, column.name
                ));
                do_step(&mut now, &mut out, Step::DropColumn(table.name.clone(), column.name.clone()))?;
            }
        }
        for column in &table.columns {
            match was.columns.iter().find(|c| c.name == column.name) {
                None => {
                    if !column.nullable && column.default.is_none() && !column.clock {
                        warnings.push(format!(
                            "the column {}.{} is required and has no default: a table with rows refuses it",
                            table.name, column.name
                        ));
                    }
                    do_step(&mut now, &mut out, Step::AddColumn(table.name.clone(), column.clone()))?;
                }
                Some(old) if (Column { constraint: String::new(), ..old.clone() }) != *column => {
                    if old.nullable && !column.nullable {
                        warnings.push(format!(
                            "the column {}.{} becomes required: a table with a row without it refuses it",
                            table.name, column.name
                        ));
                    }
                    do_step(&mut now, &mut out, Step::ChangeColumn(table.name.clone(), column.clone()))?;
                }
                Some(_) => {}
            }
        }
    }
    for table in &new.tables {
        let had = now.table(&table.name).map(|t| t.keys.clone()).unwrap_or_default();
        for key in table.keys.iter().filter(|k| !had.iter().any(|h| h.same(k))) {
            do_step(&mut now, &mut out, Step::AddKey(table.name.clone(), key.clone()))?;
        }
    }
    // the tables that go away, the ones that point to others first
    for table in now.tables.clone().iter().rev() {
        if new.table(&table.name).is_none() {
            warnings.push(format!(
                "the table {} is dropped and its data is lost (a renamed table: --rename {}=<new name>)",
                table.name, table.name
            ));
            do_step(&mut now, &mut out, Step::DropTable(table.name.clone()))?;
        }
    }
    Ok((out, warnings))
}

// ---------- a migration as Nuclear ----------

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn column_nuc(c: &Column) -> String {
    let mut args = vec![quoted(&c.name), quoted(&c.ty)];
    if c.ty == "string" {
        args.push(format!("length = {}", c.length));
    }
    if c.ty == "bigdouble" {
        args.push(format!("precision = {}", c.precision));
        args.push(format!("scale = {}", c.scale));
    }
    for (flag, on) in [
        ("nullable", c.nullable),
        ("unique", c.unique),
        ("primary", c.primary),
        ("generated", c.generated),
        ("clock", c.clock),
    ] {
        if on {
            args.push(format!("{flag} = true"));
        }
    }
    if let Some(default) = &c.default {
        args.push(format!("default = {}", quoted(default)));
    }
    format!("Column({})", args.join(", "))
}

fn key_nuc(k: &Key) -> String {
    let rule = k.on_delete.as_ref().map(|r| format!(", onDelete = {}", quoted(r))).unwrap_or_default();
    format!("Key({}, {}, {}{rule})", quoted(&k.column), quoted(&k.table), quoted(&k.target))
}

fn step_nuc(step: &Step) -> String {
    match step {
        Step::CreateTable(t) => {
            let columns: Vec<String> = t.columns.iter().map(column_nuc).collect();
            let keys: Vec<String> = t.keys.iter().map(key_nuc).collect();
            let keys = if keys.is_empty() { String::new() } else { format!(", [{}]", keys.join(", ")) };
            format!("createTable({}, [{}]{keys})", quoted(&t.name), columns.join(", "))
        }
        Step::DropTable(name) => format!("dropTable({})", quoted(name)),
        Step::AddColumn(table, c) => format!("addColumn({}, {})", quoted(table), column_nuc(c)),
        Step::DropColumn(table, name) => format!("dropColumn({}, {})", quoted(table), quoted(name)),
        Step::ChangeColumn(table, c) => format!("changeColumn({}, {})", quoted(table), column_nuc(c)),
        Step::RenameTable(old, new) => format!("renameTable({}, {})", quoted(old), quoted(new)),
        Step::RenameColumn(table, old, new) => {
            format!("renameColumn({}, {}, {})", quoted(table), quoted(old), quoted(new))
        }
        Step::AddKey(table, k) => format!("addKey({}, {})", quoted(table), key_nuc(k)),
        Step::DropKey(table, column) => format!("dropKey({}, {})", quoted(table), quoted(column)),
    }
}

/// The file of a migration: its steps and the way back, in Nuclear.
pub fn file(name: &str, up: &[Step], down: &[Step]) -> String {
    let block = |steps: &[Step]| match steps.is_empty() {
        true => "  return\n".to_string(),
        false => steps.iter().map(|s| format!("  {}\n", step_nuc(s))).collect(),
    };
    format!(
        "// The migration {name}: written once by `nuc migrate make`, then the project's.\nup() void\n{}\ndown() void\n{}",
        block(up),
        block(down)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str, ty: &str) -> Column {
        Column { name: name.to_string(), ty: ty.to_string(), length: 255, ..Column::default() }
    }

    fn tasks() -> Table {
        let id = Column { primary: true, generated: true, ..column("id", "int") };
        Table { name: "tasks".to_string(), columns: vec![id, column("title", "string")], keys: Vec::new() }
    }

    #[test]
    fn the_steps_take_one_schema_to_the_other_and_back() {
        let old = Schema { tables: vec![tasks()] };
        let mut wanted = tasks();
        wanted.columns[1].length = 500;
        wanted.columns.push(Column { nullable: true, ..column("note", "string") });
        let projects =
            Table { name: "projects".to_string(), columns: vec![tasks().columns[0].clone()], keys: Vec::new() };
        wanted.columns.push(Column { nullable: true, ..column("projectId", "int") });
        wanted.keys.push(Key {
            column: "projectId".into(),
            table: "projects".into(),
            target: "id".into(),
            on_delete: Some("cascade".into()),
            name: String::new(),
        });
        let new = Schema { tables: vec![projects, wanted] };
        let (up, warnings) = steps(&old, &new, &[]).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let mut made = old.clone();
        up.iter().for_each(|s| made.apply(s).unwrap());
        assert_eq!(made.table("tasks"), new.table("tasks"));
        let (down, warnings) = steps(&new, &old, &[]).unwrap();
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        down.iter().for_each(|s| made.apply(s).unwrap());
        assert_eq!(made, old);
        assert_eq!(steps(&old, &old, &[]).unwrap().0, Vec::new());
    }

    #[test]
    fn a_rename_keeps_the_rows_and_a_wrong_one_is_refused() {
        let old = Schema { tables: vec![tasks()] };
        let mut renamed = tasks();
        renamed.name = "todos".to_string();
        renamed.columns[1].name = "name".to_string();
        let new = Schema { tables: vec![renamed] };
        let renames = [
            Rename::Table("tasks".into(), "todos".into()),
            Rename::Column("tasks".into(), "title".into(), "name".into()),
        ];
        let (up, warnings) = steps(&old, &new, &renames).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(up.len(), 2);
        let refused = steps(&old, &new, &[Rename::Table("shops".into(), "todos".into())]).unwrap_err();
        assert_eq!(refused, "cannot rename shops: the migrations have no table shops");
    }

    #[test]
    fn sqlite_makes_a_changed_table_again() {
        let before = Schema { tables: vec![tasks()] };
        let mut after = before.clone();
        let step = Step::DropColumn("tasks".into(), "title".into());
        after.apply(&step).unwrap();
        let statements = sql(&step, &before, &after, Flavor::Sqlite).unwrap();
        assert_eq!(statements.len(), 4);
        assert!(statements[1].starts_with("INSERT INTO \"tasks__new\" (\"id\") SELECT \"id\" FROM \"tasks\""));
        assert_eq!(
            sql(&step, &before, &after, Flavor::Postgres).unwrap(),
            vec!["ALTER TABLE \"tasks\" DROP COLUMN \"title\""]
        );
    }
}
