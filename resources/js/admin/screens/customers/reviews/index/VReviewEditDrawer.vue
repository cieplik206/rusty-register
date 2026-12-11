<!-- `v-review-edit-drawer`, ported from resources/views/admin/customers/reviews/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VReviewEditDrawer',
    data() {
        return {
            review: {},
        }
    },

    methods: {
        edit(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.$refs.review.open(),

                    this.review = response.data.data
                })
                .catch(error => {
                    if (error.response.status ==422) {
                        setErrors(error.response.data.errors);
                    }
                });

        },

        update(params) {
            let formData = new FormData(this.$refs.reviewCreateForm);

            formData.append('_method', 'put');

            this.$axios.post(`${$route('admin.customers.customers.review.update', ':id')}`.replace(':id', params.id), formData)
                .then((response) => {
                    this.$refs.review.close();

                    this.$refs.review_data.get();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });
                })
                .catch(error => {
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },
    }
})
</script>

<template>
                <DataTable :src="$route('admin.customers.customers.review.index')" :isMultiRow="true" ref="review_data">

                    <template #header="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.head" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(150px, 4fr) minmax(0, 0.5fr)" :groups="[2, 3, 5, 0]" />
    </template>

                        <template v-else>
                            <div class="row datagrid-head datagrid-head-cards grid grid-cols-[2fr_1fr_minmax(150px,4fr)_0.5fr] grid-rows-1 min-w-full">
                                <div
                                    class="flex items-center gap-2.5"
                                    v-for="(columnGroup, index) in [['customer_full_name', 'product_name', 'product_review_status'], ['rating', 'created_at', 'product_review_id'], ['title', 'comment']]"
                                >
                                    <template v-if="$truthy((($can('customers.reviews.edit') || $can('customers.reviews.delete'))))">
    <label
                                            class="flex w-max cursor-pointer select-none items-center gap-1"
                                            for="mass_action_select_all_records"
                                            v-if="! index"
                                        >
                                            <input
                                                type="checkbox"
                                                id="mass_action_select_all_records"
                                                class="peer hidden"
                                                name="mass_action_select_all_records"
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
                                    <!-- Product Name, Review Status -->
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
                            <Shimmer name="datagrid.table.body" :isMultiRow="true" template="minmax(0, 2fr) minmax(0, 1fr) minmax(150px, 4fr) minmax(0, 0.5fr)" :groups="[2, 3, 5, 0]" />
    </template>

                        <template v-else>
                            <div
                                class="row grid grid-cols-1 gap-2 md:grid-cols-[2fr_1fr_minmax(150px,4fr)_0.5fr] md:gap-0 border-b px-4 py-2.5 transition-all hover:bg-gray-50 dark:border-gray-800 dark:hover:bg-gray-950 min-w-full"
                                v-for="record in available.records"
                            >
                                <!-- Name, Product, Description -->
                                <div class="flex gap-2.5">
                                    <template v-if="$truthy((($can('customers.reviews.edit') || $can('customers.reviews.delete'))))">
    <input
                                            type="checkbox"
                                            :id="`mass_action_select_record_${record.product_review_id}`"
                                            class="peer hidden"
                                            :name="`mass_action_select_record_${record.product_review_id}`"
                                            :value="record.product_review_id"
                                            v-model="applied.massActions.indices"
                                        >

                                        <label
                                            class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                            :for="`mass_action_select_record_${record.product_review_id}`"
                                        ></label>
                                    </template>
                                    <div class="flex flex-col gap-1.5">
                                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                                            {{ record.customer_full_name }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ record.product_name }}
                                        </p>

                                        <p v-html="record.product_review_status"></p>
                                    </div>
                                </div>

                                <!-- Rating, Date, Id Section -->
                                <div class="flex flex-col gap-1.5 ps-8 md:ps-0">
                                    <div class="flex">
                                        <StarRating :is-editable="false" :value="record.rating" />
    </div>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ record.created_at }}
                                    </p>

                                    <p
                                        class="text-gray-600 dark:text-gray-300"
                                    >
                                        {{ ($t('admin::app.customers.reviews.index.datagrid.review-id')).replace(':review_id', record.product_review_id) }}
                                    </p>
                                </div>

                                <!-- Title, Description -->
                                <div class="flex flex-col gap-1.5 ps-8 md:ps-0">
                                    <p class="text-base font-semibold text-gray-800 dark:text-white">
                                        {{ record.title }}
                                    </p>

                                    <p class="text-gray-600 dark:text-gray-300">
                                        {{ record.comment }}
                                    </p>
                                </div>

                                <div class="flex place-content-end items-center gap-1.5 self-center">
                                    <!-- Review Delete Button -->
                                    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                        <span
                                            :class="record.actions.find(action => action.index === 'delete')?.icon"
                                            class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"
                                        >
                                        </span>
                                    </a>

                                    <!-- View Button -->
                                    <a
                                        v-if="record.actions.find(action => action.index === 'edit')"
                                        @click="edit(record.actions.find(action => action.index === 'edit')?.url)"
                                    >
                                        <span class="icon-sort-right rtl:icon-sort-left cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 ltr:ml-1 rtl:mr-1"></span>
                                    </a>
                                </div>
                            </div>
                        </template>
                    </template>
                </DataTable>

                <!-- Drawer content -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form
                            @submit="handleSubmit($event, update)"
                            ref="reviewCreateForm"
                        >
                            <Drawer ref="review"><template #header>
                                    <div class="flex items-center justify-between">
                                        <p class="text-xl font-medium dark:text-white">
                                            {{ $t('admin::app.customers.reviews.index.edit.title') }}
    </p>

                                        <button class="primary-button ltr:mr-11 rtl:ml-11">
                                            {{ $t('admin::app.customers.reviews.index.edit.save-btn') }}
    </button>
                                    </div>
                                </template><template #content>
                                    <div class="flex flex-col gap-4 px-1.5 py-2.5">
                                        <div class="grid grid-cols-2 gap-4">
                                            <div class="">
                                                <!-- Customer Name -->
                                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.customers.reviews.index.edit.customer') }}
    </p>

                                                <p class="font-semibold text-gray-800 dark:text-white">
                                                    {{ review.name !== '' ? review.name : 'N/A' }}
                                                </p>
                                            </div>

                                            <div class="">
                                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.customers.reviews.index.edit.product') }}
    </p>

                                                <p class="font-semibold text-gray-800 dark:text-white">
                                                    {{ review.product.name }}
                                                </p>
                                            </div>

                                            <div class="">
                                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.customers.reviews.index.edit.id') }}
    </p>

                                                <p class="font-semibold text-gray-800 dark:text-white">
                                                    {{ review.id }}
                                                </p>
                                            </div>

                                            <div class="">
                                                <p class="text-xs font-semibold text-gray-600 dark:text-gray-300">
                                                    {{ $t('admin::app.customers.reviews.index.edit.date') }}
    </p>

                                                <p class="font-semibold text-gray-800 dark:text-white">
                                                    {{ review.date }}
                                                </p>
                                            </div>
                                        </div>

                                        <div class="w-full">
                                            <FormControl type="hidden" name="id" rules="required" :value="review.id" />
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.customers.reviews.index.edit.status') }}
    </FormLabel>
                                                <FormControl type="select" name="status" rules="required" :value="review.status">
                                                    <option value="approved" >
                                                        {{ $t('admin::app.customers.reviews.index.edit.approved') }}
    </option>

                                                    <option value="disapproved">
                                                        {{ $t('admin::app.customers.reviews.index.edit.disapproved') }}
    </option>

                                                    <option value="pending">
                                                        {{ $t('admin::app.customers.reviews.index.edit.pending') }}
    </option>
                                                </FormControl>
                                                <FormError control-name="status" />
    </FormField>
    </div>

                                        <div class="w-full">
                                            <p class="font-semibold text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.customers.reviews.index.edit.rating') }}
    </p>

                                            <div class="flex">
                                                <StarRating :is-editable="false" :value="review.rating" />
    </div>
                                        </div>

                                        <div class="w-full">
                                            <p class="block text-xs font-medium leading-6 text-gray-800 dark:text-white">
                                                {{ $t('admin::app.customers.reviews.index.edit.review-title') }}
    </p>

                                            <p class="font-semibold text-gray-800 dark:text-white">
                                                {{ review.title }}
                                            </p>
                                        </div>

                                        <div class="w-full">
                                            <p class="block text-xs font-semibold leading-6 text-gray-600 dark:text-gray-300">
                                                {{ $t('admin::app.customers.reviews.index.edit.review-comment') }}
    </p>

                                            <p class="text-gray-800 dark:text-white">
                                                {{ review.comment }}
                                            </p>
                                        </div>

                                        <div
                                            class="w-full"
                                            v-if="review.images.length"
                                        >
                                            <FormLabel>
                                                {{ $t('admin::app.customers.reviews.index.edit.images') }}
    </FormLabel>
                                            <div class="flex flex-wrap gap-4">
                                                <div v-for="image in review.images" :key="image.id">
                                                    <img
                                                        :src="image.url"
                                                        class="h-15 w-15 rounded-sm"
                                                        v-if="image.type === 'image'"
                                                        alt="Image"
                                                    />

                                                    <video
                                                        v-else
                                                        class="h-15 w-15 rounded-sm"
                                                        controls
                                                        autoplay
                                                    >
                                                        <source
                                                            :src="image.url"
                                                            type="video/mp4"
                                                        >
                                                    </video>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </template>
                                <!-- Drawer Header -->

                                <!-- Drawer Content -->

                            </Drawer>
    </form>
                    </AdminForm>
    </div>
</template>
