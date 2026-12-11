<!--
    The signed-out frame (login, password recovery, two-factor verification, errors before login),
    ported from resources/views/admin/components/layouts/anonymous.html: the flash messages and the page.
-->
<template>
    <div class="min-h-full">
        <FlashGroup />

        <main id="admin-main">
            <slot />
        </main>
    </div>
</template>
