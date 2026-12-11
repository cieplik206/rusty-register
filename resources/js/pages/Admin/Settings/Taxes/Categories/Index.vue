<!-- Ported from resources/views/admin/settings/taxes/categories/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VTaxCategories from '../../../../../admin/screens/settings/taxes/categories/index/VTaxCategories.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.taxes.categories.index.title')" />

        <!-- Page Title -->

        <v-tax-categories />
</template>
