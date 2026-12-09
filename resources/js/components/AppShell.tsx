import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import type { AppUser } from '../types';
import Avatar from './Avatar';
import { HomeIcon, SettingsIcon } from './icons';

interface Props {
    user: AppUser;
    active: 'home' | 'settings';
    padded?: boolean;
    children: ReactNode;
}

export default function AppShell({ user, active, padded = true, children }: Props) {
    return (
        <div className="shell">
            <nav className="sidebar">
                <div className="sidebar-top">
                    <img src="/logo.png" alt="Pacuare Reserve" className="logo" />
                    <Link
                        href="/"
                        className={`icon-link ${active === 'home' ? 'icon-link-active' : ''}`}
                        aria-label="Home"
                    >
                        <HomeIcon />
                    </Link>
                    <Link href="/" className="avatar avatar-sm" aria-label="Your notebook">
                        <Avatar user={user} />
                    </Link>
                </div>
                <div className="sidebar-bottom">
                    <Link
                        href="/settings"
                        className={`icon-link ${active === 'settings' ? 'icon-link-active' : ''}`}
                        aria-label="Settings"
                    >
                        <SettingsIcon />
                    </Link>
                    <Link href="/settings" className="avatar" aria-label={user.name}>
                        <Avatar user={user} />
                    </Link>
                </div>
            </nav>
            <main className={`content ${padded ? 'content-padded' : ''}`}>{children}</main>
        </div>
    );
}
