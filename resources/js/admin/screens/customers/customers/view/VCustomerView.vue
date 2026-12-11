<!-- `v-customer-view`, ported from resources/views/admin/customers/customers/view.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route, $t } from '@admin/runtime'
import VCreateCustomerAddress from './VCreateCustomerAddress.vue'
import VCustomerEdit from './VCustomerEdit.vue'
import VEditCustomerAddress from './VEditCustomerAddress.vue'

export default defineComponent({
    name: 'VCustomerView',
    components: { VCreateCustomerAddress, VCustomerEdit, VEditCustomerAddress },

    data() {
        return {
            customer: ($props().customer),

            isUpdating: {},
        };
    },

    methods: {
        deleteAddress(id) {
            this.$emitter.emit('open-confirm-modal', {
                message: `${$t('admin::app.customers.customers.view.address-delete-confirmation')}`,

                agree: () => {
                    this.$axios.post(`${$route('admin.customers.customers.addresses.delete', ':id')}`.replace(':id', id))
                        .then((response) => {
                            this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                            this.customer.addresses = this.customer.addresses.filter(address => address.id !== id);
                        })
                        .catch((error) => {});
                },
            });
        },

        setAsDefault(address, index) {
            this.isUpdating[index] = true;

            this.$axios.post(`${$route('admin.customers.customers.addresses.set_default', ':id')}`.replace(':id', this.customer.id), {
                set_as_default: address.id,
            })
                .then((response) => {
                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.customer.addresses = this.customer.addresses.map(address => ({
                        ...address,
                        default_address: address.id === response.data.data.id
                            ? response.data.data.default_address
                            : false,
                    }));

                    this.isUpdating[index] = false;
                })
                .catch((error) => this.isUpdating[index] = false);
        },

        updateCustomer(data) {
            this.customer = {
                ...this.customer,
                ...data.customer,
                group: {
                    ...data.group
                },
            };
        },

        addressCreated(address) {
            if (address.default_address) {
                this.customer.addresses.forEach(address => address.default_address = false);
            }

            this.customer.addresses.push({
                ...address,
                address: address.address.join('\n'),
            });
        },

        addressUpdated(updatedAddress) {
            if (updatedAddress.default_address) {
                this.customer.addresses.forEach(address => address.default_address = false);
            }

            this.customer.addresses =this.customer.addresses.map(address => {
                if (address.id === updatedAddress.id) {
                    return {
                        ...updatedAddress,
                        address: updatedAddress.address.join('\n'),
                    };
                }

                return address;
            });
        },
    },
})
</script>

<template>
                <!-- Page Title -->

                <div class="grid">
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <div class="flex items-center gap-2.5">
                            <template
                                v-if="! customer"
                                class="flex gap-5"
                            >
                                <p class="shimmer w-32 p-2.5"></p>

                                <p class="shimmer w-14 p-2.5"></p>
                            </template>

                            <template v-else>
                                <h1
                                    v-if="customer"
                                    class="text-xl font-bold leading-6 text-gray-800 dark:text-white"
                                    v-text="`${customer.first_name} ${customer.last_name}`"
                                ></h1>

                                <span
                                    v-if="customer.status"
                                    class="label-active mx-1.5 text-sm"
                                >
                                    {{ $t('admin::app.customers.customers.view.active') }}
    </span>

                                <span
                                    v-else
                                    class="label-canceled mx-1.5 text-sm"
                                >
                                    {{ $t('admin::app.customers.customers.view.inactive') }}
    </span>

                                <span
                                    v-if="customer.is_suspended"
                                    class="label-canceled text-sm"
                                >
                                    {{ $t('admin::app.customers.customers.view.suspended') }}
    </span>
                            </template>
                        </div>

                        <!-- Back Button -->
                        <a
                            :href="$route('admin.customers.customers.index')"
                            class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                        >
                            {{ $t('admin::app.customers.customers.view.back-btn') }}
    </a>
                    </div>
                </div>

                <!-- Filters -->
                <div class="mt-7 flex flex-wrap items-center gap-x-1 gap-y-2">
                    <!-- Create Order button -->
                    <template v-if="$can('sales.orders.create')">
    <div
                            class="inline-flex w-full max-w-max cursor-pointer items-center justify-between gap-x-2 px-1 py-1.5 text-center font-semibold text-gray-600 transition-all hover:rounded-md hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-800"
                            @click="$emitter.emit('open-confirm-modal', {
                                message: `${$t('admin::app.customers.customers.view.order-create-confirmation')}`,

                                agree: () => {
                                    $refs['create-order'].submit()
                                }
                            })"
                        >
                            <span class="icon-cart text-2xl"></span>

                            {{ $t('admin::app.customers.customers.view.create-order') }}
                            <!-- Create Order Form -->
                            <form
                                method="post"
                                :action="$route('admin.customers.customers.cart.store', $page.props.customer?.id)"
                                ref="create-order"
                            >
                                <input type="hidden" name="_token" :value="$csrf()" />
    </form>
                        </div>
                    </template>
                    <template v-if="$can('customers.customers.login_as_customer')">
    <a
                            class="inline-flex w-full max-w-max cursor-pointer items-center justify-between gap-x-2 px-1 py-1.5 text-center font-semibold text-gray-600 transition-all hover:rounded-md hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-800"
                            :href="$route('admin.customers.customers.login_as_customer', $page.props.customer?.id)"
                            target="_blank"
                        >
                            <span class="icon-exit text-2xl"></span>

                            {{ $t('admin::app.customers.customers.view.login-as-customer') }}
    </a>
                    </template>
                    <!-- Account Delete button -->
                    <template v-if="$can('customers.customers.delete')">
    <div
                            class="inline-flex w-full max-w-max cursor-pointer items-center justify-between gap-x-2 px-1 py-1.5 text-center font-semibold text-gray-600 transition-all hover:rounded-md hover:bg-gray-200 dark:text-gray-300 dark:hover:bg-gray-800"
                            @click="$emitter.emit('open-confirm-modal', {
                                message: `${$t('admin::app.customers.customers.view.account-delete-confirmation')}`,

                                agree: () => {
                                    $refs['delete-account'].submit()
                                }
                            })"
                        >
                            <span class="icon-cancel text-2xl"></span>

                            {{ $t('admin::app.customers.customers.view.delete-account') }}
                            <!-- Delete Customer Account -->
                            <form
                                method="post"
                                :action="$route('admin.customers.customers.delete', $page.props.customer?.id)"
                                ref="delete-account"
                            >
                                <input type="hidden" name="_token" :value="$csrf()" />
    </form>
                        </div>
                    </template>
    </div>

                <!-- Content -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left Component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
        <div class="flex justify-between">
            <!-- Total Order Count -->
            <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.customers.view.orders.count', { 'count': $len($page.props.customer?.orders) }) }}
    </p>

            <!-- Total Order Revenue -->
            <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.customers.view.orders.total-revenue', { 'revenue': $core.formatBasePrice($page.props.customer?.revenue) }) }}
    </p>
        </div>

        <DataTable :src="$route('admin.customers.customers.view', { 'id': $page.props.customer?.id, 'type': 'orders' })">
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
                    <Shimmer name="datagrid.table.head" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[3, 3, 3]" :imageGroup="2" :massAction="false" />
    </template>

                <template v-else>
                    <div class="row datagrid-head datagrid-head-cards grid grid-cols-[0.5fr_0.5fr_1fr] grid-rows-1">
                        <div
                            class="flex select-none items-center gap-2.5"
                            v-for="(columnGroup, index) in [['increment_id', 'created_at', 'status'], ['base_grand_total', 'method', 'channel_name'], ['full_name', 'customer_email', 'location', 'image']]"
                        >
                            <p class="text-gray-600 dark:text-gray-300">
                                <span class="*:after:content-['_/_']">
                                    <template v-for="column in columnGroup">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'font-medium text-gray-800 dark:text-white': applied.sort.column == column,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find(columnTemp => columnTemp.index === column)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find(columnTemp => columnTemp.index === column)?.sortable ? sort(available.columns.find(columnTemp => columnTemp.index === column)): {}
                                            "
                                        >
                                            {{ available.columns.find(columnTemp => columnTemp.index === column)?.label }}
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
                    <Shimmer name="datagrid.table.body" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[3, 3, 3]" :imageGroup="2" :massAction="false" />
    </template>

                <template v-else>
                    <div
                        v-if="available.meta.total"
                        class="row datagrid-card grid grid-cols-4 gap-y-4 border-b px-4 py-2.5 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                        v-for="record in available.records"
                    >
                        <!-- Order Id, Created, Status Section -->
                        <div class="">
                            <div class="flex gap-2.5">
                                <div class="flex flex-col gap-1.5">
                                    <p
                                        class="text-base font-semibold text-gray-800 dark:text-white"
                                    >
                                        {{ ($t('admin::app.sales.orders.index.datagrid.id')).replace(':id', record.increment_id) }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ record.created_at }}
                                    </p>

                                    <p v-html="record.status"></p>
                                </div>
                            </div>
                        </div>

                        <!-- Total Amount, Pay Via, Channel -->
                        <div class="">
                            <div class="flex flex-col gap-1.5">
                                <p class="text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $admin.formatPrice(record.base_grand_total) }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.sales.orders.index.datagrid.pay-by', { 'method': '' }) }}{{ record.method }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ record.channel_name }}
                                </p>
                            </div>
                        </div>

                        <!-- Customer, Email, Location Section -->
                        <div class="">
                            <div class="flex flex-col gap-1.5">
                                <p class="text-base text-gray-800 dark:text-white">
                                    {{ record.full_name }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ record.customer_email }}
                                </p>

                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ record.location }}
                                </p>
                            </div>
                        </div>

                        <div class="flex items-center justify-end gap-x-2">
                            <a :href="`${$route('admin.sales.orders.view', ':id')}`.replace(':id', record.id)">
                                <span class="icon-sort-right rtl:icon-sort-left cursor-pointer p-1.5 text-2xl hover:rounded-md hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"></span>
                            </a>
                        </div>
                    </div>

                    <div v-else class="table-responsive grid w-full">
                        <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
                            <!-- Placeholder Image -->
                            <img
                                :src="$asset('images/empty-placeholders/orders.svg')"
                                class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                            />

                            <div class="flex flex-col items-center">
                                <p class="text-base font-semibold text-gray-400">
                                    {{ $t('admin::app.customers.customers.view.datagrid.orders.empty-order') }}
    </p>
                            </div>
                        </div>
                    </div>
                </template>
            </template>
        </DataTable></div>

                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
        <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
            {{ $t('admin::app.customers.customers.view.invoices.count', { 'count': $len($page.props.customer?.invoices) }) }}
    </p>

        <DataTable :src="$route('admin.customers.customers.view', { 'id': $page.props.customer?.id, 'type': 'invoices' })">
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
                    <Shimmer name="datagrid.table.head" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[1, 1, 1, 1]" :massAction="false" />
    </template>

                <template v-else>
                    <div class="row datagrid-head datagrid-head-cards grid grid-cols-4 grid-rows-1">
                        <div
                            class="flex select-none items-center gap-2.5"
                            v-for="(columnGroup, index) in [['increment_id'], ['created_at'], ['base_grand_total'], ['order_id']]"
                        >
                            <p class="text-gray-600 dark:text-gray-300">
                                <span class="[&>*]:after:content-['_/_']">
                                    <template v-for="column in columnGroup">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'font-medium text-gray-800 dark:text-white': applied.sort.column == column,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find(columnTemp => columnTemp.index === column)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find(columnTemp => columnTemp.index === column)?.sortable ? sort(available.columns.find(columnTemp => columnTemp.index === column)): {}
                                            "
                                        >
                                            {{ available.columns.find(columnTemp => columnTemp.index === column)?.label }}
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
                    <Shimmer name="datagrid.table.body" :isMultiRow="true" template="repeat(4, minmax(0, 1fr))" :groups="[1, 1, 1, 1]" :massAction="false" />
    </template>

                <template v-else>
                    <div
                        v-if="available.meta.total"
                        class="row datagrid-card grid grid-cols-4 items-center border-b px-4 py-2.5 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                        v-for="record in available.records"
                    >
                        <div
                            class="flex gap-2.5"
                            :data-label="available.columns.find(column => column.index === 'increment_id')?.label"
                        >
                            <div class="flex flex-col gap-1.5">
                                <!-- Id -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($t('admin::app.customers.customers.view.invoices.increment-id')).replace(':increment_id', record.id) }}
                                </p>
                            </div>
                        </div>

                        <div
                            class="flex gap-2.5"
                            :data-label="available.columns.find(column => column.index === 'created_at')?.label"
                        >
                            <div class="flex flex-col gap-1.5">
                                <!-- Created At -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ record.created_at }}
                                </p>
                            </div>
                        </div>

                        <div
                            class="flex gap-2.5"
                            :data-label="available.columns.find(column => column.index === 'base_grand_total')?.label"
                        >
                            <div class="flex flex-col gap-1.5">
                                <!-- Grand Total -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"
                                    v-text="$admin.formatPrice(record.base_grand_total)"
                                >
                                </p>
                            </div>
                        </div>

                        <div
                            class="flex items-center justify-between gap-1.5"
                            :data-label="available.columns.find(column => column.index === 'order_id')?.label"
                        >
                            <!-- Order Id -->
                            <p
                                class="text-gray-600 dark:text-gray-300"
                                v-text="`# ${record.order_id}`"
                            >
                            </p>

                            <!-- View Button -->
                            <a
                                :href="`${$route('admin.sales.invoices.view', ':id')}`.replace(':id', record.id)"
                                class="icon-sort-right rtl:icon-sort-left cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"
                            >
                            </a>
                        </div>
                    </div>

                    <div
                        v-else
                        class="table-responsive grid w-full"
                    >
                        <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
                            <!-- Placeholder Image -->
                            <img
                                :src="$asset('images/settings/invoice.svg')"
                                class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                            />

                            <div class="flex flex-col items-center">
                                <p class="text-base font-semibold text-gray-400">
                                    {{ $t('admin::app.customers.customers.view.datagrid.invoices.empty-invoice') }}
    </p>
                            </div>
                        </div>
                    </div>
                </template>
            </template>
        </DataTable></div>

                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
        <div class="flex justify-between">
            <!-- Total Reviews Count -->
            <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.customers.view.reviews.count', { 'count': $len($page.props.customer?.reviews) }) }}
    </p>
        </div>

        <DataTable :src="$route('admin.customers.customers.view', { 'id': $page.props.customer?.id, 'type': 'reviews' })">
            <template #header="{
                isLoading,
                available,
                applied,
                selectAll,
                sort,
                performAction
            }">
                <template v-if="isLoading">
                    <Shimmer name="datagrid.table.head" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr)" :groups="[4, 3]" :massAction="false" />
    </template>

                <template v-else>
                    <div class="row datagrid-head datagrid-head-cards grid grid-cols-[2fr_1fr_1fr] grid-rows-1">
                        <div
                            class="flex select-none items-center gap-2.5"
                            v-for="(columnGroup, index) in [['product_name', 'status', 'title', 'comment'], ['rating', 'created_at', 'product_review_id']]"
                        >
                            <p class="text-gray-600 dark:text-gray-300">
                                <span class="*:after:content-['_/_']">
                                    <template v-for="column in columnGroup">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'font-medium text-gray-800 dark:text-white': applied.sort.column == column,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find(columnTemp => columnTemp.index === column)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find(columnTemp => columnTemp.index === column)?.sortable ? sort(available.columns.find(columnTemp => columnTemp.index === column)): {}
                                            "
                                        >
                                            {{ available.columns.find(columnTemp => columnTemp.index === column)?.label }}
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
                    <Shimmer name="datagrid.table.body" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(0, 1fr)" :groups="[4, 3]" :massAction="false" />
    </template>

                <template v-else>
                    <div
                        v-if="available.meta.total"
                        class="grid gap-y-4 border-b p-4 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950"
                        v-for="record in available.records"
                    >
                        <div class="flex justify-start [&>*]:flex-1">
                            <div class="flex flex-col gap-1.5">
                                <!-- Review Name -->
                                <p
                                    class="text-base font-semibold leading-none text-gray-800 dark:text-white"
                                    v-text="record.name"
                                >
                                </p>

                                <!-- Product Name -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"
                                    v-html="record.product_name"
                                >
                                </p>

                                <!-- Review Status -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"
                                    v-html="record.status"
                                >
                                </p>
                            </div>

                            <div class="flex flex-col gap-1.5">
                                <!-- Review Rating -->
                                <div class="flex">
                                    <StarRating :is-editable="false" :value="record.rating" />
    </div>

                                <!-- Review Created At -->
                                <p
                                    class="text-gray-600 dark:text-gray-300"
                                    v-html="record.created_at"
                                >
                                </p>

                                <!-- Review ID -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ ($t('admin::app.customers.customers.view.reviews.id')).replace(':id', record.product_review_id) }}
                                </p>
                            </div>
                        </div>

                        <div class="flex items-center justify-between gap-x-4">
                            <div class="flex flex-col gap-1.5">
                                <!-- Review Title -->
                                <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                                    {{ record.title }}
                                </p>

                                <!-- Review Comment -->
                                <p class="text-gray-600 dark:text-gray-300">
                                    {{ record.comment }}
                                </p>
                            </div>

                            <!-- Review associated with product -->
                            <a
                                :href="`${$route('admin.catalog.products.edit', ':id')}`.replace(':id', record.product_id)"
                                target="_blank"
                                class="icon-sort-right rtl:icon-sort-left cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"
                            >
                            </a>
                        </div>
                    </div>

                    <div
                        v-else
                        class="table-responsive grid w-full"
                    >
                        <div class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10">
                            <!-- Placeholder Image -->
                            <img
                                :src="$asset('images/empty-placeholders/reviews.svg')"
                                class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                            />

                            <div class="flex flex-col items-center">
                                <p class="text-base font-semibold text-gray-400">
                                    {{ $t('admin::app.customers.customers.view.datagrid.reviews.empty-reviews') }}
    </p>
                            </div>
                        </div>
                    </div>
                </template>
            </template>
        </DataTable></div>

                        <!-- Notes Form -->
    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
        <div class="flex justify-between">
            <p class="text-base font-semibold leading-none text-gray-800 dark:text-white">
                {{ $t('admin::app.customers.customers.view.notes.add-note') }}
    </p>
        </div>

        <AdminForm :action="$route('admin.customer.note.store', $page.props.customer?.id)" v-slot="{ meta, errors, setValues, setFieldError }">
            <div :class="`mt-7 ${($truthy(($len($page.props.customer?.notes) > 0)) ? 'border-b pb-4' : '')} dark:border-gray-800`">
                <!-- Note -->
                <FormField>
                    <FormControl type="textarea" id="note" name="note" rules="required" :label="$t('admin::app.customers.customers.view.notes.note')" :placeholder="$t('admin::app.customers.customers.view.notes.note-placeholder')" rows="3" />
                    <FormError control-name="note" />
    </FormField>
                <div class="flex items-center justify-between">
                    <label
                        class="flex w-max cursor-pointer select-none items-center gap-1"
                        for="customer_notified"
                    >
                        <input
                            type="checkbox"
                            name="customer_notified"
                            id="customer_notified"
                            value="1"
                            class="peer hidden"
                        >

                        <span class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"></span>

                        <p class="flex cursor-pointer items-center gap-x-1 font-semibold text-gray-600 hover:text-gray-800 dark:text-gray-300 dark:hover:text-gray-100">
                            {{ $t('admin::app.customers.customers.view.notes.notify-customer') }}
    </p>
                    </label>

                    <!--Note Submit Button -->
                    <button
                        type="submit"
                        class="secondary-button"
                    >
                        {{ $t('admin::app.customers.customers.view.notes.submit-btn-title') }}
    </button>
                </div>
            </div>
        </AdminForm>
        <!-- Notes List -->
        <template v-for="(note, idx1) in $values($page.props.customer?.notes)" :key="idx1">
    <div class="grid gap-1.5 border-b py-4 last:border-none dark:border-gray-800">
                <p
                    class="break-all text-base leading-6 text-gray-800 dark:text-white"

                >
                    {{ note?.note }}
                </p>

                <!-- Notes List Title and Time -->
                <p class="flex items-center gap-2 text-gray-600 dark:text-gray-300">
                    <template v-if="$truthy(note?.customer_notified)">
    <span class="icon-done h-fit rounded-full bg-blue-100 text-2xl text-blue-600 dark:text-blue-600!"></span>

                        <span v-html="$tHtml('admin::app.customers.customers.view.notes.customer-notified', { 'date': $core.formatDate(note?.created_at, 'Y-m-d H:i:s a') })"></span>
    </template><template v-else>
    <span class="icon-close h-fit rounded-full bg-red-100 text-2xl text-red-600 dark:text-red-600!"></span>

                        <span v-html="$tHtml('admin::app.customers.customers.view.notes.customer-not-notified', { 'date': $core.formatDate(note?.created_at, 'Y-m-d H:i:s a') })"></span>
    </template>
    </p>
            </div>
        </template></div>

                    </div>

                    <!-- Right Component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Information -->

                        <template v-if="! customer">
                            <Shimmer name="accordion" class="h-67.75 w-90" />
    </template>

                        <template v-else>
                            <Accordion><template #header>
                                    <div class="flex w-full">
                                        <p class="w-full p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.customers.customers.view.customer') }}
    </p>

                                        <!--Customer Edit Component -->
                                        <v-customer-edit
        :customer="customer"
        @update-customer="updateCustomer"
     />

                                    </div>
                                </template><template #content>
                                    <div class="grid gap-y-2.5">
                                        <p
                                            class="break-all font-semibold text-gray-800 dark:text-white"
                                            v-text="`${customer.first_name} ${customer.last_name}`"
                                        >
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ ($t('admin::app.customers.customers.view.email')).replace(':email', customer.email ?? 'N/A') }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ ($t('admin::app.customers.customers.view.phone')).replace(':phone', customer.phone ?? 'N/A') }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ ($t('admin::app.customers.customers.view.gender')).replace(':gender', customer.gender ?? 'N/A') }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ ($t('admin::app.customers.customers.view.date-of-birth')).replace(':dob', customer.date_of_birth ?? 'N/A') }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ ($t('admin::app.customers.customers.view.group')).replace(':group_code', customer.group?.name ?? 'N/A') }}
                                        </p>
                                    </div>
                                </template>

                            </Accordion>
    </template>

                        <template v-if="! customer">
                            <Shimmer name="accordion" class="h-67.75 w-90" />
    </template>

                        <template v-else>
                            <!-- Addresses listing-->
                            <Accordion><template #header>
                                    <div class="flex w-full">
                                        <!-- Address Title -->
                                        <p class="w-full p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                            {{ ($t('admin::app.customers.customers.view.address.count')).replace(':count', customer.addresses.length) }}
                                        </p>

                                        <!-- Address Create component -->
                                        <v-create-customer-address @address-created="addressCreated" />

    <!-- Customer Address Modal -->
                                    </div>
                                </template><template #content>
                                    <template v-if="customer.addresses.length">
                                        <div
                                            class="grid gap-y-2.5"
                                            v-for="(address, index) in customer.addresses"
                                        >
                                            <p
                                                class="label-pending"
                                                v-if="address.default_address"
                                            >
                                                {{ $t('admin::app.customers.customers.view.default-address') }}
    </p>

                                            <p class="break-all font-semibold text-gray-800 dark:text-white">
                                                {{ `${address.first_name} ${address.last_name}` }}

                                                <template v-if="address.company_name">
                                                    ({{ address.company_name }})
                                                </template>
                                            </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                <template v-if="address.address">
                                                    {{ address.address.split('\n').join(', ') }},
                                                </template>

                                                {{ address.city }},
                                                {{ address.state }},
                                                {{ address.country }},
                                                {{ address.postcode }}
                                            </p>

                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ ($t('admin::app.customers.customers.view.phone')).replace(':phone', address.phone ?? 'N/A') }}
                                            </p>

                                            <!-- E-mail -->
                                            <p class="text-gray-600 dark:text-gray-300">
                                                {{ ($t('admin::app.customers.customers.view.email')).replace(':email', address.email ?? 'N/A') }}
                                            </p>

                                            <div class="flex items-center gap-2.5">
                                                <!-- Edit Address -->
                                                <v-edit-customer-address
        :address="address"
        @address-updated="addressUpdated"
     />

                                                <!-- Delete Address -->
                                                <template v-if="$can('customers.addresses.delete')">
    <p
                                                        class="cursor-pointer text-red-600 transition-all hover:underline"
                                                        @click="deleteAddress(address.id)"
                                                    >
                                                        {{ $t('admin::app.customers.customers.view.delete') }}
    </p>
                                                </template>
                                                <!-- Set Default Address -->
                                                <template v-if="! address.default_address">
                                                    <Button button-type="button" class="flex cursor-pointer justify-center text-sm text-blue-600 transition-all hover:underline" :title="$t('admin::app.customers.customers.view.set-as-default')" :loading="isUpdating[index]" :disabled="isUpdating[index]" @click="setAsDefault(address, index)" />
    </template>
                                            </div>

                                            <span
                                                v-if="index != customer?.addresses.length - 1"
                                                class="mb-4 mt-4 block w-full border-b dark:border-gray-800"
                                            ></span>
                                        </div>
                                    </template>

                                    <template v-else>
                                        <!-- Empty Address Container -->
                                        <div class="flex items-center gap-5 py-2.5">
                                            <img
                                                :src="$asset('images/settings/address.svg')"
                                                class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                                            />

                                            <div class="flex flex-col gap-1.5">
                                                <p class="text-base font-semibold text-gray-400">
                                                    {{ $t('admin::app.customers.customers.view.empty-title') }}
    </p>

                                                <p class="text-gray-400">
                                                    {{ $t('admin::app.customers.customers.view.empty-description') }}
    </p>
                                            </div>
                                        </div>
                                    </template>
                                </template>

                            </Accordion>
    </template>

                    </div>
                </div>
</template>
