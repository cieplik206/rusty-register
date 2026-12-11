<!-- `v-rma-reasons`, ported from resources/views/admin/sales/rma/reasons/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VRmaReasons',
    data() {
        return {
            reason: {},

            selectedLocales: 0,
        }
    },

    methods: {
        updateOrCreate(params, { resetForm, setErrors  }) {
            let formData = new FormData(this.$refs.createReasonsForm);

            let url;

            const messageInput = formData.get('title');

            const sanitizedMessage = this.sanitizeInput(messageInput);

            formData.set('title', sanitizedMessage);

            url = `${$route('admin.sales.rma.reasons.store')}`;

            if (params.id) {
                url = `${$route('admin.sales.rma.reasons.update', ':id')}`.replace(':id', params.id);

                formData.append('_method', 'put');
            }

            this.$axios.post(url, formData, {
                    headers: {
                        'Content-Type': 'multipart/form-data'
                    }
                })
                .then((response) => {
                    this.$refs.reasonsModal.close();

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

        sanitizeInput(input) {
            const tempDiv = document.createElement('div');

            tempDiv.textContent = input;

            return tempDiv.innerHTML;
        },

        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    this.reason = response.data;

                    this.$refs.reasonsModal.toggle();
                });
        },

        resetForm() {
            this.reason = {};

            this.reasonResolutions = [];
        },
    },
})
</script>

<template>
                <div>
                    <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                        <!-- Title -->
                        <p class="text-xl font-bold text-gray-800 dark:text-white">
                            {{ $t('admin::app.sales.rma.reasons.index.title') }}
    </p>

                        <template v-if="$can('sales.rma.reasons.create')">
    <!-- Create Button -->
                            <div class="flex items-center gap-x-2.5">
                                <button
                                    class="primary-button"
                                    @click="selectedLocales=0; resetForm(); $refs.reasonsModal.toggle()"
                                >
                                    {{ $t('admin::app.sales.rma.reasons.index.create-btn') }}
    </button>
                            </div>
                        </template>
    </div>

                    <DataTable :src="$route('admin.sales.rma.reasons.index')" ref="datagrid">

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
                                :style="'grid-template-columns: repeat(' + (record.actions.length ? 8 : 6) + ', 1fr);'"
                            >
                                <template v-if="$truthy((($truthy(($can('sales.rma.reasons.edit'))) || $truthy(($can('sales.rma.reasons.delete'))))))">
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

                                <!-- Name -->
                                <p v-html="record.status"></p>

                                <!-- Resolution Type -->
                                <p v-text="record.resolution_types"></p>

                                <!-- Resolution Type -->
                                <p v-text="record.position"></p>

                                <!-- Direction -->
                                <p v-text="record.created_at"></p>

                                <!-- Actions -->
                                <div class="flex justify-end">

                                    <template v-if="$truthy(($can('sales.rma.reasons.edit')))">
    <a @click="selectedLocales=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                            <span
                                                :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                class="cursor-pointer rounded-md p-1 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                            >
                                            </span>
                                        </a>
                                    </template>
                                    <template v-if="$truthy(($can('sales.rma.reasons.delete')))">
    <a @click="performAction(record.actions.find(action => action.method === 'DELETE'))">
                                            <span
                                                :class="record.actions.find(action => action.method === 'DELETE')?.icon"
                                                class="icon-delete cursor-pointer rounded-md p-2 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                :title="record.actions.find(action => action.method === 'DELETE')?.title"
                                            >
                                            </span>
                                        </a>
                                    </template>
    </div>
                            </div>
                        </template>
                    </DataTable>
                    <!-- Modal Component -->
                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                        <form
                            @submit="handleSubmit($event, updateOrCreate)"
                            ref="createReasonsForm"
                        >

                                <Dialog ref="reasonsModal"><template #header>
                                        <p v-if="! selectedLocales" class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.reasons.create.create-title') }}
    </p>

                                        <p v-else class="text-lg font-bold text-gray-800 dark:text-white">
                                            {{ $t('admin::app.sales.rma.reasons.edit.edit-title') }}
    </p>
                                    </template><template #content>

                                        <FormControl type="hidden" name="id" v-model="reason.id" />
                                        <!-- Reason -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.sales.rma.reasons.create.reason') }}
    </FormLabel>
                                            <FormControl type="text" name="title" rules="required" :value="$old('title')" v-model="reason.title" :label="$t('admin::app.sales.rma.reasons.create.reason')" :placeholder="$t('admin::app.sales.rma.reasons.create.reason')" />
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

                                            <FormControl type="switch" name="status" value="1" :label="$t('admin::app.sales.rma.reasons.create.status')" :checked="(reason.status == 1) ? 1 : 0" />
    </FormField>
                                        <!-- Position -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.categories.create.position') }}
    </FormLabel>
                                            <FormControl type="number" name="position" rules="required|min_value:1" :value="$old('position')" v-model="reason.position" :label="$t('admin::app.catalog.categories.create.position')" :placeholder="$t('admin::app.catalog.categories.create.enter-position')" />
                                            <FormError control-name="position" />
    </FormField>
                                        <!-- Resolution Type -->
                                        <FormField>
                                            <FormLabel class="required">
                                                {{ $t('admin::app.configuration.index.sales.rma.resolution-type') }}
    </FormLabel>
                                            <v-field
                                                name="resolution_type[]"
                                                :label="$t('admin::app.configuration.index.sales.rma.resolution-type')"
                                                v-model="reason.reasonResolutions"
                                                rules="required"
                                                multiple
                                            >
                                                <select
                                                    name="resolution_type[]"
                                                    class="flex w-full min-h-10 py-2 px-3 border rounded-md text-sm text-gray-600 dark:text-gray-300 transition-all hover:border-gray-400 dark:hover:border-gray-400 focus:border-gray-400 dark:focus:border-gray-400 dark:bg-gray-900 dark:border-gray-800"
                                                    :class="[errors['resolution_type[]'] ? 'border border-red-600 hover:border-red-600' : '']"
                                                    v-model="reason.reasonResolutions"
                                                    rules="required"
                                                    :label="$t('admin::app.configuration.index.sales.rma.resolution-type')"
                                                    multiple
                                                >
                                                    <option value="return">
                                                        {{ $t('admin::app.configuration.index.sales.rma.return') }}
    </option>

                                                    <option value="cancel_items">
                                                        {{ $t('admin::app.configuration.index.sales.rma.cancel-items') }}
    </option>
                                                </select>
                                            </v-field>

                                            <FormError control-name="resolution_type" />
    <FormError control-name="resolution_type[]" />
    </FormField>

                                    </template><template #footer>
                                        <div class="flex items-center gap-x-2.5">
                                            <!-- Save Button -->
                                            <button
                                                type="submit"
                                                class="primary-button"
                                            >
                                                {{ $t('admin::app.sales.rma.reasons.create.save-btn') }}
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
