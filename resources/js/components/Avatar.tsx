import type { AppUser } from '../types';

export function initials(name: string): string {
    const parts = name.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) {
        return '?';
    }
    const first = parts[0]?.[0] ?? '';
    const last = parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? '') : '';

    return (first + last).toUpperCase();
}

export default function Avatar({ user }: { user: AppUser }) {
    if (user.pictureUrl) {
        return <img src={user.pictureUrl} alt="" referrerPolicy="no-referrer" className="avatar-image" />;
    }

    return <>{initials(user.name)}</>;
}
