export function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='));
    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

/** A JSON request outside Inertia's router, for endpoints that answer without a page. */
export async function send(
    url: string,
    method: 'POST' | 'PUT' | 'DELETE',
    body: unknown,
    { keepalive = false } = {},
): Promise<Response> {
    return fetch(url, {
        method,
        keepalive,
        credentials: 'same-origin',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-XSRF-TOKEN': xsrfToken(),
        },
        body: JSON.stringify(body),
    });
}
