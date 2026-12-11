<!-- Ported from resources/views/admin/reporting/view.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VReportingStatsTable from '../../../admin/screens/reporting/view/VReportingStatsTable.vue'
</script>

<template>
    <Head :title="$t($cat('admin::app.reporting.', $page.props.entity, '.index.', $requestQuery('type')))" />

        <v-reporting-stats-table />
</template>
