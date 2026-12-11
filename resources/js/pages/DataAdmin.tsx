import { Form, Head, Link, usePage } from '@inertiajs/react';

import type { AppAuthorizedUserView, SharedProps, SqlResultView, TableInfoView } from '../types';

interface Props {
    appUsers: AppAuthorizedUserView[];
    tables: TableInfoView[];
    selectedTable: string;
    columns: string[];
    rows: unknown[][];
    total: number;
    page: number;
    perPage: number;
    error: string | null;
}

function formatCell(value: unknown): string {
    if (value === null || value === undefined) {
        return '—';
    }

    switch (typeof value) {
        case 'string':
            return value;
        case 'number':
        case 'boolean':
        case 'bigint':
            return value.toString();
        default:
            return JSON.stringify(value);
    }
}

function SqlResult({ result }: { result: SqlResultView }) {
    if (result.affected !== null) {
        return <p className="notice">Statement executed — {result.affected} row(s) affected.</p>;
    }

    if (result.columns.length === 0) {
        return <p className="notice">Statement executed.</p>;
    }

    return (
        <div className="result-wrap">
            <table className="table">
                <thead>
                    <tr>
                        {result.columns.map((column, index) => (
                            <th key={`${column}-${index}`}>{column}</th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {result.rows.map((row, rowIndex) => (
                        <tr key={rowIndex}>
                            {row.map((cell, cellIndex) => (
                                <td key={cellIndex}>{formatCell(cell)}</td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

export default function DataAdmin({
    appUsers,
    tables,
    selectedTable,
    columns,
    rows,
    total,
    page,
    perPage,
    error,
}: Props) {
    const { user, message, sqlResult, sqlError, errors } = usePage<SharedProps>().props;
    const pages = Math.max(1, Math.ceil(total / perPage));

    return (
        <>
            <Head title="Database admin - Pacuare Reserve" />
            <main className="page">
                <div className="admin-shell">
                    <div className="card card-wide-x">
                        <h1 className="title">App database</h1>
                        <p className="lead">
                            {user ? <>Signed in as {user.email}. </> : null}
                            Tables in the application database. Changes here feed new notebook spaces immediately.
                        </p>
                        <p className="lead">
                            <Link href="/">Back to the app</Link>
                        </p>
                        {message ? <p className="notice">{message}</p> : null}
                        {sqlError ? <p className="error">{sqlError}</p> : null}
                        {error ? <p className="error">{error}</p> : null}
                        {sqlResult ? <SqlResult result={sqlResult} /> : null}

                        <div className="admin-grid">
                            <nav className="table-list" aria-label="Tables">
                                {tables.map((table) => (
                                    <Link
                                        key={table.name}
                                        href={`/admin?table=${encodeURIComponent(table.name)}`}
                                        className={table.name === selectedTable ? 'active' : ''}
                                    >
                                        {table.name}
                                        <span className="content-muted"> ({table.rowCount})</span>
                                    </Link>
                                ))}
                            </nav>

                            <div>
                                <p className="content-title">{selectedTable || 'No tables'}</p>
                                {total > 0 ? (
                                    <>
                                        <div className="result-wrap">
                                            <table className="table">
                                                <thead>
                                                    <tr>
                                                        {columns.map((column) => (
                                                            <th key={column}>{column}</th>
                                                        ))}
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {rows.map((row, rowIndex) => (
                                                        <tr key={rowIndex}>
                                                            {row.map((cell, cellIndex) => (
                                                                <td key={cellIndex}>{formatCell(cell)}</td>
                                                            ))}
                                                        </tr>
                                                    ))}
                                                </tbody>
                                            </table>
                                        </div>
                                        <div className="row">
                                            <span className="content-muted">
                                                {total} row(s) · page {page} of {pages}
                                            </span>
                                            {page > 1 ? (
                                                <Link
                                                    href={`/admin?table=${encodeURIComponent(selectedTable)}&page=${page - 1}`}
                                                    className="secondary-button"
                                                >
                                                    Previous
                                                </Link>
                                            ) : null}
                                            {page < pages ? (
                                                <Link
                                                    href={`/admin?table=${encodeURIComponent(selectedTable)}&page=${page + 1}`}
                                                    className="secondary-button"
                                                >
                                                    Next
                                                </Link>
                                            ) : null}
                                        </div>
                                    </>
                                ) : (
                                    <p className="content-muted">No rows in this table.</p>
                                )}
                            </div>
                        </div>
                    </div>

                    <div className="card card-wide-x">
                        <h2 className="title">App authorized users</h2>
                        <p className="lead">
                            Who may sign in and use the app. Users get the dashboard; admins can also reach this
                            console. Managed only here.
                        </p>

                        <Form action="/admin/app-users" method="post" className="row">
                            <input
                                type="email"
                                name="email"
                                placeholder="name@example.com"
                                required
                                className="input"
                            />
                            <select name="role" className="input" defaultValue="user">
                                <option value="user">User</option>
                                <option value="admin">Admin</option>
                            </select>
                            <button type="submit" className="primary-button">
                                Add
                            </button>
                        </Form>
                        {errors?.email ? <p className="error">{errors.email}</p> : null}

                        <table className="table">
                            <thead>
                                <tr>
                                    <th>Email</th>
                                    <th>Role</th>
                                    <th>Added by</th>
                                    <th></th>
                                </tr>
                            </thead>
                            <tbody>
                                {appUsers.map((appUser) => {
                                    const otherRole = appUser.role === 'admin' ? 'user' : 'admin';
                                    const isSelf = user?.email === appUser.email;

                                    return (
                                        <tr key={appUser.email}>
                                            <td>
                                                {appUser.email}
                                                {isSelf ? ' (you)' : ''}
                                            </td>
                                            <td>{appUser.role}</td>
                                            <td>{appUser.addedBy ?? '—'}</td>
                                            <td>
                                                <div className="row">
                                                    <Form
                                                        action={`/admin/app-users/${encodeURIComponent(appUser.email)}/role`}
                                                        method="post"
                                                    >
                                                        <input type="hidden" name="role" value={otherRole} />
                                                        <button type="submit" className="secondary-button">
                                                            Make {otherRole}
                                                        </button>
                                                    </Form>
                                                    {!isSelf ? (
                                                        <Form
                                                            action={`/admin/app-users/${encodeURIComponent(appUser.email)}/remove`}
                                                            method="post"
                                                        >
                                                            <button type="submit" className="danger-button">
                                                                Remove
                                                            </button>
                                                        </Form>
                                                    ) : null}
                                                </div>
                                            </td>
                                        </tr>
                                    );
                                })}
                            </tbody>
                        </table>
                    </div>

                    <div className="card card-wide-x">
                        <h2 className="title">SQL command line</h2>
                        <Form action="/admin/sql" method="post">
                            <textarea
                                name="sql"
                                className="code-area"
                                placeholder="SELECT * FROM pacuare_raw LIMIT 5;"
                                required
                            />
                            {errors?.sql ? <p className="error">{errors.sql}</p> : null}
                            <div className="row">
                                <button type="submit" className="primary-button">
                                    Run SQL
                                </button>
                            </div>
                        </Form>
                    </div>

                    <div className="card card-wide-x">
                        <h2 className="title">SQL import</h2>
                        <p className="lead">
                            Paste a SQL script or upload a .sql file. It runs in a single transaction — if any statement
                            fails, nothing is imported.
                        </p>
                        <Form action="/admin/import" method="post">
                            <textarea
                                name="sql"
                                className="code-area"
                                placeholder="INSERT INTO pacuare_raw (...) VALUES (...);"
                            />
                            <div className="row">
                                <input type="file" name="sql_file" accept=".sql,text/plain" className="input" />
                                <button type="submit" className="primary-button">
                                    Import SQL
                                </button>
                            </div>
                        </Form>
                    </div>
                </div>
            </main>
        </>
    );
}
