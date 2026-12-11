<!-- Ported from resources/views/admin/catalog/products/index.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VCreateProductForm from '../../../../admin/screens/catalog/products/index/VCreateProductForm.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.products.index.title')" />

        <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
            <p class="text-xl font-bold text-gray-800 dark:text-white">
                {{ $t('admin::app.catalog.products.index.title') }}
    </p>

            <div class="flex items-center gap-x-2.5">
                <!-- Export Modal -->
                <DataTableExport :src="$route('admin.catalog.products.index')" />

                <template v-if="$can('catalog.products.create')">
    <v-create-product-form />
                </template>

            </div>
        </div>

        <!-- Datagrid -->
        <DataTable :src="$route('admin.catalog.products.index')" :isMultiRow="true">
            <!-- Datagrid Header -->

            <template #header="{
                isLoading,
                available,
                applied,
                selectAll,
                sort,
                performAction
            }">
                <template v-if="isLoading">
                    <Shimmer name="datagrid.table.head" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr)" :groups="[3, 3, 3]" :imageGroup="1" />
    </template>

                <template v-else>
                    <div class="row datagrid-head datagrid-head-cards grid grid-cols-[2fr_1fr_1fr] grid-rows-1">
                        <div
                            class="flex select-none items-center gap-2.5"
                            v-for="(columnGroup, index) in ([['name', 'sku', 'attribute_family'], ['base_image', 'price', 'quantity', 'product_id'], ['status', 'category_name', 'type']] as string[][])"
                        >
                            <template v-if="$truthy((($can('catalog.products.edit') || $can('catalog.products.delete'))))">
    <label
                                    class="flex w-max cursor-pointer select-none items-center gap-1"
                                    for="mass_action_select_all_records"
                                    v-if="! index"
                                >
                                    <input
                                        type="checkbox"
                                        name="mass_action_select_all_records"
                                        id="mass_action_select_all_records"
                                        class="peer hidden"
                                        :checked="['all', 'partial'].includes(applied.massActions.meta.mode)"
                                        @change="selectAll"
                                    >

                                    <span
                                        class="icon-uncheckbox cursor-pointer rounded-md text-2xl"
                                        :class="[
                                            applied.massActions.meta.mode === 'all' ? 'peer-checked:icon-checked peer-checked:text-blue-600' : (
                                                applied.massActions.meta.mode === 'partial' ? 'peer-checked:icon-checkbox-partial peer-checked:text-blue-600' : ''
                                            ),
                                        ]"
                                    >
                                    </span>
                                </label>
                            </template>
                            <p class="text-gray-600 dark:text-gray-300">
                                <span class="[&>*]:after:content-['_/_']">
                                    <template v-for="column in columnGroup">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'font-medium text-gray-800 dark:text-white': applied.sort.column == column,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find((columnTemp: any) => columnTemp.index === column)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find((columnTemp: any) => columnTemp.index === column)?.sortable ? sort(available.columns.find((columnTemp: any) => columnTemp.index === column)): {}
                                            "
                                        >
                                            {{ available.columns.find((columnTemp: any) => columnTemp.index === column)?.label }}
                                        </span>
                                    </template>
                                </span>

                                <i
                                    class="align-text-bottom text-base text-gray-800 dark:text-white ltr:ml-1.5 rtl:mr-1.5"
                                    :class="[applied.sort.order === 'asc' ? 'icon-down-stat': 'icon-up-stat']"
                                    v-if="columnGroup.includes(applied.sort.column)"
                                ></i>
                            </p>
                        </div>
                    </div>
                </template>
            </template>

            <template #body="{
                isLoading,
                available,
                applied,
                selectAll,
                sort,
                performAction
            }">
                <template v-if="isLoading">
                    <Shimmer name="datagrid.table.body" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr)" :groups="[3, 3, 3]" :imageGroup="1" :mobileLines="9" :mobileImage="true" />
    </template>

                <template v-else>
                    <div
                        class="row border-b px-2 py-2.5 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950 sm:px-4 md:grid md:grid-cols-[2fr_1fr_1fr] md:grid-rows-1 md:gap-1.5"
                        v-for="record in available.records"
                    >
                        <!-- Mobile Layout -->
                        <div class="block space-y-3 md:hidden">
                            <!-- Header Row with Checkbox, Name and Actions -->
                            <div class="flex items-start justify-between gap-3">
                                <div class="flex items-start gap-2.5">
                                    <template v-if="$truthy((($can('catalog.products.edit') || $can('catalog.products.delete'))))">
    <input
                                            type="checkbox"
                                            :name="`mass_action_select_record_${record.product_id}`"
                                            :id="`mass_action_select_record_${record.product_id}`"
                                            :value="record.product_id"
                                            class="peer hidden"
                                            v-model="applied.massActions.indices"
                                        >

                                        <label
                                            class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                            :for="`mass_action_select_record_${record.product_id}`"
                                        ></label>
                                    </template>
                                    <div class="relative shrink-0">
                                        <template v-if="record.base_image">
                                            <img
                                                class="h-12 w-12 rounded-sm object-cover sm:h-16 sm:w-16"
                                                :src='record.base_image'
                                            />

                                            <span class="absolute -bottom-1 -right-1 rounded-full bg-darkPink px-1 text-xs font-bold leading-normal text-white">
                                                {{ record.images_count }}
                                            </span>
                                        </template>

                                        <template v-else>
                                            <div class="relative h-12 w-12 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert sm:h-16 sm:w-16">
                                                <img :src="$asset('images/product-placeholders/front.svg')" class="h-full w-full object-cover">

                                                <p class="absolute bottom-0 w-full text-center text-[6px] font-semibold text-gray-400">
                                                    {{ $t('admin::app.catalog.products.index.datagrid.product-image') }}
    </p>
                                            </div>
                                        </template>
                                    </div>

                                    <div class="flex flex-col gap-1 flex-1">
                                        <p class="break-all text-sm font-semibold text-gray-800 dark:text-white sm:text-base">
                                            {{ record.name }}
                                        </p>

                                        <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                            {{ ($t('admin::app.catalog.products.index.datagrid.id-value')).replace(':id', record.product_id) }}
                                        </p>

                                        <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                            {{ ($t('admin::app.catalog.products.index.datagrid.sku-value')).replace(':sku', record.sku) }}
                                        </p>

                                        <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                            {{ ($t('admin::app.catalog.products.index.datagrid.attribute-family-value')).replace(':attribute_family', record.attribute_family) }}
                                        </p>

                                        <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                            {{ record.category_name ?? 'N/A' }}
                                        </p>

                                        <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                            {{ record.type }}
                                        </p>

                                        <p class="text-sm font-semibold text-gray-800 dark:text-white sm:text-base">
                                            {{ $admin.formatPrice(record.price) }}
                                        </p>

                                        <div>
                                            <div v-if="($page.props.stockOnChildrenTypes).includes(record.type)">
                                                <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                                    <span class="text-red-600">N/A</span>
                                                </p>
                                            </div>

                                            <div v-else-if="($page.props.stockDisabledTypes).includes(record.type) || ! Number(record.manage_stock)">
                                                <p class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm">
                                                    <span class="text-gray-500 dark:text-gray-400">
                                                        {{ $t('admin::app.catalog.products.index.datagrid.stock-disabled') }}
    </span>
                                                </p>
                                            </div>

                                            <div v-else>
                                                <p
                                                    class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm"
                                                    v-if="record.quantity > 0"
                                                >
                                                    <span class="text-green-600">
                                                        {{ ($t('admin::app.catalog.products.index.datagrid.qty-value')).replace(':qty', record.quantity) }}
                                                    </span>
                                                </p>

                                                <p
                                                    class="text-xs text-gray-600 dark:text-gray-300 sm:text-sm"
                                                    v-else
                                                >
                                                    <span class="text-red-600">
                                                        {{ $t('admin::app.catalog.products.index.datagrid.out-of-stock') }}
    </span>
                                                </p>
                                            </div>
                                        </div>

                                        <p :class="[record.status ? 'label-active': 'label-info']">
                                            {{ record.status ? ($t('admin::app.catalog.products.index.datagrid.active')) : ($t('admin::app.catalog.products.index.datagrid.disable')) }}
                                        </p>
                                    </div>
                                </div>

                                <div class="flex items-center gap-1">
                                    <span
                                        class="cursor-pointer rounded-md p-1.5 text-xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800"
                                        :class="action.icon"
                                        v-text="! action.icon ? action.title : ''"
                                        v-for="action in record.actions"
                                        @click="performAction(action)"
                                    >
                                    </span>
                                </div>
                            </div>
                        </div>

                        <!-- Desktop Layout (Hidden on Mobile) -->
                        <div class="hidden md:contents">
                            <!-- Name, SKU, Attribute Family Columns -->
                            <div class="flex gap-2.5">
                                <template v-if="$truthy((($can('catalog.products.edit') || $can('catalog.products.delete'))))">
    <input
                                        type="checkbox"
                                        :name="`mass_action_select_record_${record.product_id}`"
                                        :id="`mass_action_select_record_${record.product_id}`"
                                        :value="record.product_id"
                                        class="peer hidden"
                                        v-model="applied.massActions.indices"
                                    >

                                    <label
                                        class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                        :for="`mass_action_select_record_${record.product_id}`"
                                    ></label>
                                </template>
                                <div class="flex flex-col gap-1.5">
                                    <p class="break-all text-base font-semibold text-gray-800 dark:text-white">
                                        {{ record.name }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ ($t('admin::app.catalog.products.index.datagrid.sku-value')).replace(':sku', record.sku) }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ ($t('admin::app.catalog.products.index.datagrid.attribute-family-value')).replace(':attribute_family', record.attribute_family) }}
                                    </p>
                                </div>
                            </div>

                            <!-- Image, Price, Id, Stock Columns -->
                            <div class="flex gap-1.5">
                                <div class="relative">
                                    <template v-if="record.base_image">
                                        <img
                                            class="max-h-16.25 min-h-16.25 min-w-16.25 max-w-16.25 rounded-sm"
                                            :src='record.base_image'
                                        />

                                        <span class="absolute bottom-px rounded-full bg-darkPink px-1.5 text-xs font-bold leading-normal text-white ltr:left-px rtl:right-px">
                                            {{ record.images_count }}
                                        </span>
                                    </template>

                                    <template v-else>
                                        <div class="relative h-15 max-h-15 w-full max-w-15 rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert">
                                            <img :src="$asset('images/product-placeholders/front.svg')">

                                            <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                                {{ $t('admin::app.catalog.products.index.datagrid.product-image') }}
    </p>
                                        </div>
                                    </template>
                                </div>

                                <div class="flex flex-col gap-1.5">
                                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                                        {{ $admin.formatPrice(record.price) }}
                                    </p>

                                    <!-- Parent Product Quantity -->
                                    <div v-if="($page.props.stockOnChildrenTypes).includes(record.type)">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <span class="text-red-600">N/A</span>
                                        </p>
                                    </div>

                                    <div v-else-if="($page.props.stockDisabledTypes).includes(record.type) || ! Number(record.manage_stock)">
                                        <p class="text-gray-600 dark:text-gray-300">
                                            <span class="text-gray-500 dark:text-gray-400">
                                                {{ $t('admin::app.catalog.products.index.datagrid.stock-disabled') }}
    </span>
                                        </p>
                                    </div>

                                    <div v-else>
                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-if="record.quantity > 0"
                                        >
                                            <span class="text-green-600">
                                                {{ ($t('admin::app.catalog.products.index.datagrid.qty-value')).replace(':qty', record.quantity) }}
                                            </span>
                                        </p>

                                        <p
                                            class="text-gray-600 dark:text-gray-300"
                                            v-else
                                        >
                                            <span class="text-red-600">
                                                {{ $t('admin::app.catalog.products.index.datagrid.out-of-stock') }}
    </span>
                                        </p>
                                    </div>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ ($t('admin::app.catalog.products.index.datagrid.id-value')).replace(':id', record.product_id) }}
                                    </p>
                                </div>
                            </div>

                            <!-- Status, Category, Type Columns -->
                            <div class="flex items-center justify-between gap-x-4">
                                <div class="flex flex-col gap-1.5">
                                    <p :class="[record.status ? 'label-active': 'label-info']">
                                        {{ record.status ? ($t('admin::app.catalog.products.index.datagrid.active')) : ($t('admin::app.catalog.products.index.datagrid.disable')) }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ record.category_name ?? 'N/A' }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ record.type }}
                                    </p>
                                </div>

                                <p
                                    class="flex items-center gap-1.5"
                                    v-if="available.actions.length"
                                >
                                    <span
                                        class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                        :class="action.icon"
                                        v-text="! action.icon ? action.title : ''"
                                        v-for="action in record.actions"
                                        @click="performAction(action)"
                                    >
                                    </span>
                                </p>
                            </div>
                        </div>
                    </div>
                </template>
            </template>
        </DataTable>
</template>
