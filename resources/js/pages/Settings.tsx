import { Form, Head, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import AppShell from '../components/AppShell';
import Avatar from '../components/Avatar';
import type { AuthorizedUserView, SharedProps, SpaceView } from '../types';

interface Props {
    space: SpaceView | null;
    authorizedUsers: AuthorizedUserView[] | null;
}

type NotebookAction = 'reset' | 'delete';

/**
 * A confirmation dialog for a destructive notebook action. Cancel (or
 * dismissing via the backdrop or Escape) performs no request; only the
 * confirm button posts.
 */
function ConfirmDialog({
    title,
    message,
    confirmLabel,
    confirmClass,
    onConfirm,
    onCancel,
}: {
    title: string;
    message: string;
    confirmLabel: string;
    confirmClass: string;
    onConfirm: () => void;
    onCancel: () => void;
}) {
    const cancelRef = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        cancelRef.current?.focus();
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key === 'Escape') {
                onCancel();
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [onCancel]);

    return (
        <div
            className="dialog-overlay"
            onMouseDown={(event) => {
                if (event.target === event.currentTarget) {
                    onCancel();
                }
            }}
        >
            <div className="dialog-card" role="dialog" aria-modal="true" aria-labelledby="confirm-title">
                <p className="dialog-title" id="confirm-title">
                    {title}
                </p>
                <p className="content-text">{message}</p>
                <div className="dialog-actions">
                    <button type="button" ref={cancelRef} className="secondary-button" onClick={onCancel}>
                        Cancel
                    </button>
                    <button type="button" className={confirmClass} aria-label={confirmLabel} onClick={onConfirm}>
                        {confirmLabel}
                    </button>
                </div>
            </div>
        </div>
    );
}

export default function Settings({ space, authorizedUsers }: Props) {
    const { user, message, errors } = usePage<SharedProps>().props;
    const [pendingAction, setPendingAction] = useState<NotebookAction | null>(null);

    if (!user) {
        return null;
    }

    return (
        <>
            <Head title="Settings - Pacuare Reserve" />
            <AppShell user={user} active="settings">
                <div className="section">
                    {message ? <p className="notice">{message}</p> : null}

                    <section className="settings-card">
                        <div className="profile-header">
                            <div className="profile-avatar">
                                <Avatar user={user} />
                            </div>
                            <div className="profile-info">
                                <p className="content-title">
                                    {user.name}
                                    {user.role === 'admin' ? <span className="badge">admin</span> : null}
                                </p>
                                <p className="content-muted">{user.email}</p>
                            </div>
                        </div>
                        <Form action="/auth/logout" method="post">
                            <button type="submit" className="secondary-button">
                                Sign out
                            </button>
                        </Form>
                    </section>

                    {space && (space.status === 'ready' || space.status === 'error') ? (
                        <section className="settings-card">
                            <p className="content-title">Your notebook</p>
                            <p className="content-text">
                                {space.status === 'ready'
                                    ? 'Your notebook environment is ready.'
                                    : `Something went wrong setting up your notebook${space.lastError ? `: ${space.lastError}` : '.'}`}
                            </p>
                            {space.status === 'ready' ? (
                                <p className="content-muted">
                                    &quot;Update&quot; re-pulls the latest marimo/system image and restarts your
                                    notebook&apos;s container. Your notebook code and data live on a separate volume and
                                    aren&apos;t touched.
                                </p>
                            ) : null}
                            <div className="row">
                                {space.status === 'ready' ? (
                                    <Form action="/notebook/update" method="post">
                                        <button type="submit" className="secondary-button">
                                            Update
                                        </button>
                                    </Form>
                                ) : null}
                                <button
                                    type="button"
                                    className="secondary-button"
                                    onClick={() => setPendingAction('reset')}
                                >
                                    Reset
                                </button>
                                <button
                                    type="button"
                                    className="danger-button"
                                    onClick={() => setPendingAction('delete')}
                                >
                                    Delete
                                </button>
                            </div>
                        </section>
                    ) : null}

                    {authorizedUsers ? (
                        <section className="settings-card">
                            <p className="content-title">Authorized users</p>
                            <p className="content-muted">
                                Anyone signing in with Google must have an entry here. Admins can manage this list.
                            </p>

                            <Form action="/admin/users" method="post" className="row">
                                <input
                                    type="email"
                                    name="email"
                                    placeholder="name@example.com"
                                    required
                                    className="input"
                                />
                                <select name="role" className="input" defaultValue="member">
                                    <option value="member">Member</option>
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
                                    {authorizedUsers.map((authorizedUser) => {
                                        const otherRole = authorizedUser.role === 'admin' ? 'member' : 'admin';
                                        const isSelf = authorizedUser.email === user.email;

                                        return (
                                            <tr key={authorizedUser.email}>
                                                <td>
                                                    {authorizedUser.email}
                                                    {isSelf ? ' (you)' : ''}
                                                </td>
                                                <td>{authorizedUser.role}</td>
                                                <td>{authorizedUser.addedBy ?? '—'}</td>
                                                <td>
                                                    <div className="row">
                                                        <Form
                                                            action={`/admin/users/${encodeURIComponent(authorizedUser.email)}/role`}
                                                            method="post"
                                                        >
                                                            <input type="hidden" name="role" value={otherRole} />
                                                            <button type="submit" className="secondary-button">
                                                                Make {otherRole}
                                                            </button>
                                                        </Form>
                                                        {!isSelf ? (
                                                            <Form
                                                                action={`/admin/users/${encodeURIComponent(authorizedUser.email)}/remove`}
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
                        </section>
                    ) : null}
                </div>
            </AppShell>

            {pendingAction === 'reset' ? (
                <ConfirmDialog
                    title="Reset your notebook?"
                    message="Your data will be replaced with a fresh copy of pacuare_raw. Your notebook code is kept."
                    confirmLabel="Reset notebook"
                    confirmClass="primary-button"
                    onConfirm={() => {
                        setPendingAction(null);
                        router.post('/notebook/reset');
                    }}
                    onCancel={() => setPendingAction(null)}
                />
            ) : null}

            {pendingAction === 'delete' ? (
                <ConfirmDialog
                    title="Delete your notebook?"
                    message="This removes your notebook container and volume — your notebook code and data will be lost. This cannot be undone."
                    confirmLabel="Delete notebook"
                    confirmClass="danger-button"
                    onConfirm={() => {
                        setPendingAction(null);
                        router.post('/notebook/destroy');
                    }}
                    onCancel={() => setPendingAction(null)}
                />
            ) : null}
        </>
    );
}
