export interface AppUser {
    id: number;
    email: string;
    name: string;
    pictureUrl: string | null;
    role: 'admin' | 'user';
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

export interface AppAuthorizedUserView {
    email: string;
    role: 'admin' | 'user';
    addedBy: string | null;
}

type JsonValue = string | number | boolean | null | JsonValue[] | { [key: string]: JsonValue };

export interface SqlResultView {
    columns: string[];
    rows: JsonValue[][];
    affected: number | null;
}

export interface TableInfoView {
    name: string;
    columns: string[];
    rowCount: number;
}

export interface SharedProps {
    [key: string]: unknown;
    name: string;
    status?: string | null;
    message?: string | null;
    sqlResult?: SqlResultView | null;
    sqlError?: string | null;
    user: AppUser | null;
    devAuth: boolean;
    errors?: Record<string, string>;
}
