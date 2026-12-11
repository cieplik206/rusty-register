<!-- Ported from resources/views/admin/settings/currencies/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCurrencies from '../../../../admin/screens/settings/currencies/index/VCurrencies.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.currencies.index.title')" />

        <v-currencies />
</template>
