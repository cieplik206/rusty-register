<!-- `v-rma-status`, ported from resources/views/admin/sales/rma/statuses/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VRmaStatus',
    data() {
        return {
            rules: {},

            defaultStatus: '',

            selectedRules: 0,
        }
    },

    methods: {
        updateOrCreate(params, {
            resetForm,
            setErrors
        }) {
            let formData = new FormData(this.$refs.createRmaStatusForm);

            let url;

            url = `${$route('admin.sales.rma.statuses.store')}`;

            if (params.id) {
                url = `${$route('admin.sales.rma.statuses.update', ':id')}`.replace(':id', params.id);

                formData.append('_method', 'put');
            }

            this.$axios.post(url, formData, {
                    headers: {
                        'Content-Type': 'multipart/form-data'
                    }
                })
                .then((response) => {
                    this.$refs.rulesModal.close();

                    this.$emitter.emit('add-flash', {
                        type: 'success',
                        message: response.data.message
                    });

                    this.$refs.datagrid.get();

                    resetForm();
                })
                .catch(error => {
                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.rules = response.data;

                    this.defaultStatus = response.data.default;

                    this.$refs.rulesModal.toggle();
                });
        },

        resetForm() {
            this.reason = {};

            this.reasonResolutions = [];

            this.rules = {
                color: '#000000'
            };
        },
    },
})
</script>

<template>
                <div>
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <!-- Title -->
                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.sales.rma.rma-status.index.title') }}
    </p>

                        <template v-if="$can('sales.rma.statuses.create')">
    <!-- Create Button -->
                            <div class="flex items-center gap-x-2.5">
                                <button
                                    class="primary-button"
                                    @click="selectedRules=0; resetForm(); $refs.rulesModal.toggle()"
                                >
                                    {{ $t('admin::app.sales.rma.rma-status.index.create-btn') }}
    </button>
                            </div>
                        </template>
    </div>

                    <DataTable :src="$route('admin.sales.rma.statuses.index')" ref="datagrid">

                        <!-- DataGrid Body -->
                        <template #body="{
                            isLoading,
                            available,
                            applied,
                            selectAll,
                            sort,
                            performAction
                        }">
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="'grid-template-columns: repeat(' + (record.actions.length ? 6 : 4) + ', 1fr);'"
                            >
                                <template v-if="$truthy((($truthy(($can('sales.rma.statuses.edit'))) || $truthy(($can('sales.rma.statuses.delete'))))))">
    <input
                                        type="checkbox"
                                        :name="`mass_action_select_record_${record.id}`"
                                        :id="`mass_action_select_record_${record.id}`"
                                        :value="record.id"
                                        class="peer hidden"
                                        v-model="applied.massActions.indices"
                                    >

                                    <label
                                        class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                        :for="`mass_action_select_record_${record.id}`"
                                    >
                                    </label>
                                </template>
                                <!-- ID -->
                                <p v-text="record.id"></p>

                                <!-- Code -->
                                <p v-text="record.title"></p>

                                <!-- Color -->
                                <p v-html="record.color"></p>

                                <!-- Status -->
                                <p v-html="record.status"></p>

                                <!-- Actions -->
                                <div class="flex justify-end">
                                    <template v-if="$truthy(($can('sales.rma.statuses.edit')))">
    <a @click="selectedRules=1; editModal(record.actions.find(action => action.method === 'GET').url)">
                                            <span
                                                :class="record.actions.find(action => action.title === 'Edit')?.icon"
                                                class="cursor-pointer rounded-md p-1 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                :title="record.actions.find(action => action.title === 'Edit')?.title"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$truthy(($can('sales.rma.statuses.delete')))">
    <span v-if="record.default != 1">
                                            <a @click="performAction(record.actions.find(action => action.method === 'DELETE'))">
                                                <span
                                                    :class="record.actions.find(action => action.method === 'DELETE')?.icon"
                                                    class="icon-delete cursor-pointer rounded-md p-2 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.method === 'DELETE')?.title"
                                                >
                                                </span>
                                            </a>
                                        </span>
                                    </template>
    </div>
                            </div>
                        </template>
                    </DataTable>
                    <!-- Modal Component -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                        <form
                            @submit="handleSubmit($event, updateOrCreate)"
                            ref="createRmaStatusForm"
                        >

                                <Dialog ref="rulesModal"><template #header>
                                        <p v-if="! selectedRules" class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.rma-status.create.create-title') }}
    </p>

                                        <p v-else class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.rma-status.edit.edit-title') }}
    </p>
                                    </template><template #content>

                                        <FormControl type="hidden" name="id" v-model="rules.id" />
                                        <div v-if="! selectedRules">
                                            <!-- Status Title -->
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.customers.reviews.index.datagrid.title') }}
    </FormLabel>
                                                <FormControl type="text" name="title" rules="required" :value="$old('title')" v-model="rules.title" :label="$t('admin::app.customers.reviews.index.datagrid.title')" :placeholder="$t('admin::app.customers.reviews.index.datagrid.title')" />
                                                <FormError control-name="title" />
    </FormField>
                                            <!-- Status -->
                                            <FormField>
                                                <FormLabel>
                                                    {{ $t('admin::app.sales.rma.reasons.create.status') }}
    </FormLabel>
                                                <input
                                                    type="hidden"
                                                    name="status"
                                                    value="0"
                                                />

                                                <FormControl type="switch" name="status" value="1" :label="$t('admin::app.sales.rma.rules.create.status')" :checked="(rules.status == 1) ? 1 : 0" />
    </FormField>
    </div>

                                        <div v-else>
                                            <!-- Status Title -->
                                            <FormField>
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.customers.reviews.index.datagrid.title') }}
    </FormLabel>
                                                <FormControl type="text" name="title" rules="required" :value="$old('title')" v-model="rules.title" :label="$t('admin::app.customers.reviews.index.datagrid.title')" :placeholder="$t('admin::app.customers.reviews.index.datagrid.title')" :readOnly="defaultStatus == 1" />
                                                <FormError control-name="title" />
    </FormField>
                                            <!-- Status -->
                                            <div v-if="defaultStatus == 1">
                                                <FormField>
                                                    <FormLabel>
                                                        {{ $t('admin::app.sales.rma.reasons.create.status') }}
    </FormLabel>
                                                    <p
                                                        v-if="rules.status == 1"
                                                        class="label-active"
                                                    >
                                                        {{ $t('admin::app.sales.rma.reasons.index.datagrid.enabled') }}
    </p>

                                                    <p
                                                        v-else
                                                        class="label-canceled"
                                                    >
                                                        {{ $t('admin::app.sales.rma.reasons.index.datagrid.disabled') }}
    </p>

                                                    <input
                                                        type="hidden"
                                                        name="status"
                                                        value="0"
                                                    />

                                                    <FormControl type="hidden" name="status" value="1" :label="$t('admin::app.sales.rma.rules.create.status')" :checked="(rules.status == 1) ? 1 : 0" />
    </FormField>
    </div>

                                            <!-- Status -->
                                            <div v-else>
                                                <FormField>
                                                    <FormLabel>
                                                        {{ $t('admin::app.sales.rma.reasons.create.status') }}
    </FormLabel>
                                                    <input
                                                        type="hidden"
                                                        name="status"
                                                        value="0"
                                                    />

                                                    <FormControl type="switch" name="status" value="1" :label="$t('admin::app.sales.rma.rules.create.status')" :checked="(rules.status == 1) ? 1 : 0" />
    </FormField>
    </div>
                                        </div>

                                         <!-- Color -->
                                        <FormField class="w-2/6">
                                            <FormLabel>
                                                {{ $t('admin::app.catalog.attributes.create.color') }}
    </FormLabel>
                                            <FormControl type="color" name="color" rules="required" v-model="rules.color" :placeholder="$t('admin::app.catalog.attributes.create.color')" />
                                            <FormError control-name="color" />
    </FormField>

                                    </template><template #footer>
                                        <div class="flex items-center gap-x-2.5">
                                            <!-- Save Button -->
                                            <button
                                                type="submit"
                                                class="primary-button"
                                            >
                                                {{ $t('admin::app.sales.rma.rma-status.create.save-btn') }}
    </button>
                                        </div>
                                    </template>
                                    <!-- Modal Header -->

                                    <!-- Modal Content -->

                                    <!-- Modal Footer -->

                                </Dialog>

                        </form>
                    </AdminForm>
    </div>
</template>
