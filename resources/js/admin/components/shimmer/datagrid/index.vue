<!-- Ported from resources/views/admin/components/shimmer/datagrid/index.html -->
<script setup lang="ts">
defineProps<{ card?: any; columns?: any; groups?: any; imageGroup?: any; isMultiRow?: any; massAction?: any; template?: any }>()
</script>

<template>
    <div>
        <Shimmer name="datagrid.toolbar" />
        <div class="mt-4 flex">
            <div class="w-full">
                <div class="table-responsive box-shadow grid w-full overflow-hidden rounded-sm bg-white dark:bg-gray-900">
                    <!-- `card` is forwarded rather than left to default from `isMultiRow` inside each part, so this placeholder and the one the datagrid swaps in for it agree about whether the grid cards on a phone. -->
                    <Shimmer name="datagrid.table.head" :isMultiRow="$props.isMultiRow" :card="$props.card" :groups="$props.groups" :massAction="$props.massAction" :template="$props.template" :columns="$props.columns" />
                    <Shimmer name="datagrid.table.body" :isMultiRow="$props.isMultiRow" :card="$props.card" :groups="$props.groups" :imageGroup="$props.imageGroup" :massAction="$props.massAction" :template="$props.template" :columns="$props.columns" />
    </div>
            </div>
        </div>
    </div>
</template>
