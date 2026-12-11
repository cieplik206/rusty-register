<!-- Ported from resources/views/admin/sales/rma/reasons/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VRmaReasons from '../../../../../admin/screens/sales/rma/reasons/index/VRmaReasons.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.reasons.index.title')" />

        <!-- Title -->

        <v-rma-reasons />
</template>
