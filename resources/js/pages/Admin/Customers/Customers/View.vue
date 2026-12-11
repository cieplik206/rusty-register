<!-- Ported from resources/views/admin/customers/customers/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCustomerView from '../../../../admin/screens/customers/customers/view/VCustomerView.vue'
</script>

<template>
    <Head :title="$t('admin::app.customers.customers.view.title')" />

        <v-customer-view />

        <!-- Customer Address Form -->

        <!-- Customer Address Form -->
</template>
