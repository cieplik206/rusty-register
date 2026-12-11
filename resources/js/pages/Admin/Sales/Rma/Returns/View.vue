<!-- Ported from resources/views/admin/sales/rma/returns/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VAdminRmaView from '../../../../../admin/screens/sales/rma/returns/view/VAdminRmaView.vue'
</script>

<template>
    <Head :title="$t('admin::app.sales.rma.all-rma.view.title', { 'id': $page.props.rma?.id })" />

        <!-- Page Title -->

        <v-admin-rma-view />
</template>
