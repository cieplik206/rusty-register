<!-- Ported from resources/views/admin/customers/groups/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateGroup from '../../../../admin/screens/customers/groups/index/VCreateGroup.vue'
</script>

<template>
    <Head :title="$t('admin::app.customers.groups.index.title')" />

        <v-create-group />
</template>
