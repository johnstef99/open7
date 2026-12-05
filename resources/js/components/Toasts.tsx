import { router, usePage } from '@inertiajs/react';
import { useEcho } from '@laravel/echo-react';
import { useCallback, useEffect, useState } from 'react';

import type { Notice, User } from '../types';

interface Toast {
    id: number;
    title: string;
    body?: string;
    url?: string;
}

/** Flash messages from the server, plus live notices like invites and friend requests. */
export default function Toasts({ user }: { user: User | null }) {
    const { flash } = usePage();
    const [toasts, setToasts] = useState<Toast[]>([]);

    const show = useCallback((toast: Omit<Toast, 'id'>) => {
        const id = Date.now() + Math.random();
        setToasts((current) => [...current.slice(-2), { ...toast, id }]);
        setTimeout(() => setToasts((current) => current.filter((other) => other.id !== id)), 8000);
    }, []);

    useEffect(() => {
        if (typeof flash.status === 'string') show({ title: flash.status });
    }, [flash, show]);

    return (
        <div className={`chat-toasts notice-toasts ${toasts.length > 0 ? 'visible' : ''}`} aria-live="polite">
            {user && <Inbox user={user} onNotice={show} />}
            {toasts.map((toast) => (
                <button
                    key={toast.id}
                    type="button"
                    className="chat-toast"
                    onClick={() => {
                        setToasts((current) => current.filter((other) => other.id !== toast.id));
                        if (toast.url) router.visit(toast.url);
                    }}
                >
                    <strong>{toast.title}</strong>
                    {toast.body && <span>{toast.body}</span>}
                </button>
            ))}
        </div>
    );
}

function Inbox({ user, onNotice }: { user: User; onNotice: (toast: Omit<Toast, 'id'>) => void }) {
    useEcho<Notice>(`users.${user.id}`, 'notice', (notice) => {
        if (window.location.pathname === notice.url) return;
        onNotice({ title: notice.title, body: notice.body, url: notice.url });
    });

    return null;
}
