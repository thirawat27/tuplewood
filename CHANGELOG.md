# Changelog

All notable changes to tuplewood.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-31

### Added

- Statements made from names, without SQL: `q.Insert`, `q.Update`, `q.Upsert`, `q.Delete` and `q.Find`, and `shop.Count`, `shop.Exists` and `shop.Lookup` for one value.
- A search for words and parts of words, also in Thai: `shop.CreateSearch` and `q.Search`.
- Pages of a result: `q.Page` and `q.Total`.
- `shop.CreateTable`, `shop.AddColumn` and `shop.CreateIndex` make only what is not there yet. `shop.Tables`, `shop.Columns`, `shop.Indexes`, `shop.HasColumn` and `shop.ColumnType` tell what is there.
- `shop.Migrate` and `shop.Version` bring the file of an older program up to date.
- `shop.Savepoint`, `shop.Release` and `shop.RollbackTo`: a transaction inside another one.
- CSV into a table (`shop.ImportCsv`, `shop.LoadCsv`), results into files (`q.SaveCsv`, `q.SaveJson`), `q.Json`, and the bytes of a file as a value and back (`q.SetFile`, `q.SaveFile`).
- A backup in steps for a progress bar (`shop.BackupStart`, `shop.BackupStep`, `shop.BackupPercent`), and `shop.Restore`.
- A second file in the same statements: `shop.Attach` and `shop.Detach`.
- `shop.Check`, `shop.Vacuum`, `shop.TimeLimit`, `shop.BusyWait`, `shop.ForeignKeys`, `shop.Pragma` and `shop.SetPragma`.
- `q.First`, `q.Column` and `q.Plan`.
- `Db_ErrorKind` and `Db_ErrorCode` tell errors apart; `Db_Today`, `Db_Now` and `Db_IsoDate` give dates that sort.
- A second module, `db_frame`: `q.Frame` and `shop.SaveFrame` for the frames of the package dataframe.
- A third module, `db_class`: the classes `SqlDatabase` and `SqlQuery`, with chained calls. It needs a QBNex newer than 3.1.0; the other modules do not.
- `docs/reference.md` names every statement and function. New examples: `catalog.bas`, `report.bas` and `api.bas`.

### Changed

- `q.Cells` is about four times as fast, running a large `SELECT` and `q.Csv` about twice, and `q.Str` takes a third less time. The rows of a query take about half the memory.
- `q.Cells` without rows gives one empty row that is as wide as the result, not one cell.
- A call that takes longer than `shop.TimeLimit` is stopped; there is no limit unless the program sets one.
- The package dataframe is installed along with this one. A program that imports `db` alone does not contain it.

### Fixed

- The library loads on a Windows without the Visual C++ redistributable: it needed `VCRUNTIME140.dll`.

### Upgrading

- Programs for 0.1.1 compile and run as they are. A SUB, FUNCTION or variable of your own whose name is one of the new ones with its `Db_` or `DbQuery_` in front, such as `Db_Count` or `DbQuery_Find`, needs another name.
- A program that you give away needs the library of this version next to it: an older `qb_tuplewood` there is refused by `Open` with a message.
- Files of 0.1.0 and 0.1.1 open as they are, and those programs open the files of this version.

## [0.1.1] - 2026-12-23

### Fixed

- Queries in an array are kept when the array grows with `REDIM _PRESERVE`.
- A query whose `Exec` or `Fetch` failed has no rows, not those of the run before.
- `q.Cells` keeps the reason in `LastError` when the query fails.

### Added

- Libraries for macOS x64 and Windows arm64.

## [0.1.0] - 2026-12-10

### Added

- The module `db`: `Db` opens a SQLite file, runs SQL, and makes transactions and backups; `DbQuery` takes values by name and reads rows, as an array or as CSV too.
