<!-- Ported from resources/views/admin/marketing/search-seo/sitemaps/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateSitemaps from '../../../../../admin/screens/marketing/search-seo/sitemaps/index/VCreateSitemaps.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.search-seo.sitemaps.index.title')" />

        <!-- Create Sitemap Vue Component -->
        <v-create-sitemaps />
</template>
