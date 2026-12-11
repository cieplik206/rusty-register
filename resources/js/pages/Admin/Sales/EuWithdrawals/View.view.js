// The own scripts of resources/views/admin/sales/eu-withdrawals/view.html, run once as the page ran them.
document.addEventListener('click', async function (event) {
    const button = event.target.closest('[data-eu-clipboard]');

    if (! button) {
        return;
    }

    event.preventDefault();

    const text = button.getAttribute('data-eu-clipboard');
    const message = button.getAttribute('data-eu-clipboard-message') || 'Copied';

    try {
        if (navigator.clipboard && window.isSecureContext) {
            await navigator.clipboard.writeText(text);
        } else {
            const ta = document.createElement('textarea');
            ta.value = text;
            ta.style.position = 'fixed';
            ta.style.opacity = '0';
            document.body.appendChild(ta);
            ta.select();
            document.execCommand('copy');
            document.body.removeChild(ta);
        }

        const emitter = window.emitter;

        if (emitter) {
            emitter.emit('add-flash', { type: 'success', message: message });
        }
    } catch (err) {
        console.error('Copy failed:', err);
    }
});
