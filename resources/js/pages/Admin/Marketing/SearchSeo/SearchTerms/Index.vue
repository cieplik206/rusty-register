<!-- Ported from resources/views/admin/marketing/search-seo/search-terms/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateSitemaps from '../../../../../admin/screens/marketing/search-seo/search-terms/index/VCreateSitemaps.vue'
</script>

<template>
    <Head :title="$t('admin::app.marketing.search-seo.search-terms.index.title')" />

        <!-- Create Sitemap Vue Component -->
        <v-create-sitemaps />
</template>
