<!-- Ported from resources/views/admin/sales/rma/rules/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VRmaRules from '../../../../../admin/screens/sales/rma/rules/index/VRmaRules.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.rules.index.title')" />

        <!-- Title -->

        <v-rma-rules />
</template>
