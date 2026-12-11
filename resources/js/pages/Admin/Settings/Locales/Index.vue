<!-- Ported from resources/views/admin/settings/locales/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VLocales from '../../../../admin/screens/settings/locales/index/VLocales.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.locales.index.title')" />

        <v-locales />
</template>
