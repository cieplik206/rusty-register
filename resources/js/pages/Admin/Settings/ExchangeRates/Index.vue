<!-- Ported from resources/views/admin/settings/exchange-rates/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VExchangeRates from '../../../../admin/screens/settings/exchange-rates/index/VExchangeRates.vue'
</script>

<template>
    <Head :title="$t('admin::app.settings.exchange-rates.index.title')" />

        <v-exchange-rates />
</template>
