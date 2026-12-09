export interface AppUser {
    id: number;
    email: string;
    name: string;
    pictureUrl: string | null;
    role: 'admin' | 'member';
}

export type SpaceStatus = 'provisioning' | 'ready' | 'error' | 'deleted';

export interface SpaceView {
    status: SpaceStatus;
    lastError: string | null;
}

export interface AuthorizedUserView {
    email: string;
    role: 'admin' | 'member';
    addedBy: string | null;
}

export interface SharedProps {
    [key: string]: unknown;
    name: string;
    status?: string | null;
    message?: string | null;
    user: AppUser | null;
    devAuth: boolean;
    errors?: Record<string, string>;
}
