<!-- Ported from resources/views/admin/marketing/search-seo/url-rewrites/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateSitemaps from '../../../../../admin/screens/marketing/search-seo/url-rewrites/index/VCreateSitemaps.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.search-seo.url-rewrites.index.title')" />

        <!-- Create Sitemap Vue Component -->
        <v-create-sitemaps />
</template>
