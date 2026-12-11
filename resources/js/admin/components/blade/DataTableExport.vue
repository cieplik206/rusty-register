<!-- `admin::datagrid.export`: exports the list as CSV, XLS or XLSX. -->
<script setup lang="ts">
import VDatagridExport from '../internal/datagrid/export/VDatagridExport.vue'
</script>

<template>
    <VDatagridExport>
        <div class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800">
            <span class="icon-admin-export text-xl text-gray-600"></span>
            {{ $t('admin::app.export.export') }}
        </div>
    </VDatagridExport>
</template>
