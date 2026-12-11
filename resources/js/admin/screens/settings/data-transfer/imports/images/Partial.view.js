// The own scripts of resources/views/admin/settings/data-transfer/imports/images.html, run once as the page ran them.
(function () {
    /**
     * Both elements are looked up on every call, and the listener sits on
     * the document rather than the select. This script is parsed before the
     * root Vue app mounts, and mounting replaces these nodes — anything
     * held on to beforehand is detached by the time the field is touched.
     */
    function sync () {
        var panel = document.getElementById('import-images-panel');
        var type = document.getElementById('import-type');

        if (! panel || ! type) {
            return;
        }

        var withImages = JSON.parse(panel.dataset.imageTypes || '[]');

        panel.classList.toggle('hidden', withImages.indexOf(type.value) === -1);
    }

    document.addEventListener('change', function (event) {
        if (event.target && event.target.id === 'import-type') {
            sync();
        }
    });

    window.addEventListener('load', sync);

    document.addEventListener('inertia:navigate', function () {
        setTimeout(sync);
    });
})();
