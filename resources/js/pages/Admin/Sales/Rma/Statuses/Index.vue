<!-- Ported from resources/views/admin/sales/rma/statuses/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VRmaStatus from '../../../../../admin/screens/sales/rma/statuses/index/VRmaStatus.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.rma-status.index.title')" />

        <!-- Title -->

        <v-rma-status />
</template>
