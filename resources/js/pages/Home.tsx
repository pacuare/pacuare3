import { Form, Head, Link, usePage } from '@inertiajs/react';

import AppShell from '../components/AppShell';
import type { SharedProps, SpaceView } from '../types';

interface Props {
    space: SpaceView | null;
    error: string | null;
}

function AuthError({ error, className }: { error: string | null; className: string }) {
    if (error === 'not_authorized') {
        return (
            <p className={className}>
                That Google account isn&apos;t on the Pacuare Reserve authorized list. Ask an admin to add you.
            </p>
        );
    }
    if (error === 'google_no_email') {
        return <p className={className}>Google did not share an email address for that account.</p>;
    }
    if (error === 'google_error') {
        return <p className={className}>Something went wrong signing in with Google. Please try again.</p>;
    }

    return null;
}

export default function Home({ space, error }: Props) {
    const { user, message, devAuth } = usePage<SharedProps>().props;

    if (!user) {
        return (
            <>
                <Head title="Pacuare Reserve" />
                <main className="page">
                    <div className="card">
                        <h1 className="title">Pacuare Reserve</h1>
                        <AuthError error={error} className="error" />
                        {message ? <p className="notice">{message}</p> : null}
                        <div className="row">
                            <p className="lead">
                                Sign in with your Google account to access your notebook environment.
                            </p>
                            <a href="/auth/google/redirect" className="button">
                                Sign in with Google
                            </a>
                        </div>
                        {devAuth ? (
                            <div className="row">
                                <Form action="/auth/dev-login" method="post">
                                    <button type="submit" className="link-button">
                                        Dev sign-in (local)
                                    </button>
                                </Form>
                                <p className="lead">
                                    Local development only — signs in as the configured dev admin without Google.
                                </p>
                            </div>
                        ) : null}
                    </div>
                </main>
            </>
        );
    }

    const spaceReady = space?.status === 'ready';

    return (
        <>
            <Head title="Pacuare Reserve" />
            <AppShell user={user} active="home" padded={!spaceReady}>
                {spaceReady ? (
                    <iframe src="/notebook/app/" title="Your notebook" className="notebook-iframe" />
                ) : (
                    <div className="center-column">
                        <AuthError error={error} className="content-error" />
                        {message ? <p className="content-muted">{message}</p> : null}

                        {!space || space.status === 'deleted' ? (
                            <>
                                <p className="content-text">You have not yet initialized your notebook server.</p>
                                <Form action="/notebook/provision" method="post">
                                    <button type="submit" className="primary-button">
                                        Initialize
                                    </button>
                                </Form>
                            </>
                        ) : space.status === 'provisioning' ? (
                            <>
                                <p className="content-text">
                                    Setting up your notebook environment. This copies the reserve data into your own
                                    sandbox and starts marimo -- it can take a minute.
                                </p>
                                <Link href="/" className="secondary-button">
                                    Refresh
                                </Link>
                            </>
                        ) : space.status === 'error' ? (
                            <>
                                <p className="content-error">
                                    Something went wrong setting up your notebook
                                    {space.lastError ? `: ${space.lastError}` : '.'}
                                </p>
                                <Form action="/notebook/provision" method="post">
                                    <button type="submit" className="primary-button">
                                        Try again
                                    </button>
                                </Form>
                            </>
                        ) : null}
                    </div>
                )}
            </AppShell>
        </>
    );
}
