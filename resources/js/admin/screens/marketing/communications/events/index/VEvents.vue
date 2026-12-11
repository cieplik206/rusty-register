<!-- `v-events`, ported from resources/views/admin/marketing/communications/events/index.html -->
<script>
import { defineComponent } from 'vue'
import { $route } from '@admin/runtime'

export default defineComponent({
    name: 'VEvents',
    data() {
        return {
            selectedEvents: {},

            isLoading: false,
        }
    },

    computed: {
        gridsCount() {
            let count = this.$refs.datagrid.available.columns.length;

            if (this.$refs.datagrid.available.actions.length) {
                ++count;
            }

            if (this.$refs.datagrid.available.massActions.length) {
                ++count;
            }

            return count;
        },
    },

    methods: {
        updateOrCreate(params, { resetForm, setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.eventCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.marketing.communications.events.update')}` : `${$route('admin.marketing.communications.events.store')}`, formData)
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.emailEvents.toggle();

                    this.$refs.datagrid.get();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        editModal(url) {
            this.$axios.get(url)
                .then((response) => {
                    if (response.data.id) {
                        this.selectedEvents = response.data;

                        this.$refs.emailEvents.toggle();
                    } else {
                        this.$emitter.emit('add-flash', { type: 'error', message: response.data.message });
                    }
                })
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error', message: error.response.data.message
                }));
        },
    }
})
</script>

<template>
                <div class="flex justify-between gap-4 max-sm:flex-wrap">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.marketing.communications.events.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <!-- Create Button -->
                        <template v-if="$can('marketing.communications.events.create')">
    <div
                                class="primary-button"
                                @click="selectedEvents={}; $refs.emailEvents.toggle()"
                            >
                                {{ $t('admin::app.marketing.communications.events.index.create-btn') }}
    </div>
                        </template>
    </div>
                </div>

                <DataTable :src="$route('admin.marketing.communications.events.index')" ref="datagrid" :shimmer-columns="4">
                    <template #body="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <template v-if="isLoading">
                            <Shimmer name="datagrid.table.body" :columns="4" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${gridsCount}, minmax(0, 1fr))`"
                        >
                            <!-- Id -->
                            <p>{{ record.id }}</p>

                            <!-- Status -->
                            <p>{{ record.name }}</p>

                            <!-- Email -->
                            <p>{{ record.date }}</p>

                                <!-- Actions -->
                                <template v-if="$can('marketing.communications.events.edit') || $can('marketing.communications.events.delete')">
    <div class="flex justify-end">
                                        <template v-if="$can('marketing.communications.events.edit')">
    <a @click="id=1; editModal(record.actions.find(action => action.index === 'edit')?.url)">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'edit')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.marketing.communications.events.index.datagrid.edit')}`)?.title"
                                                >
                                                </span>
                                            </a>
                                        </template>
                                        <template v-if="$can('marketing.communications.events.delete')">
    <a @click="performAction(record.actions.find(action => action.index === 'delete'))">
                                                <span
                                                    :class="record.actions.find(action => action.index === 'delete')?.icon"
                                                    class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                    :title="record.actions.find(action => action.title === `${$t('admin::app.marketing.communications.events.index.datagrid.delete')}`)?.title"
                                                >
                                                </span>
                                            </a>
                                        </template>
    </div>
                                </template>
    </div>
                        </template>
                    </template>
                </DataTable>

                <!-- Email Events form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="eventCreateForm"
                    >

                        <Dialog ref="emailEvents"><template #header>
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="selectedEvents"
                                >
                                    {{ $t('admin::app.marketing.communications.events.index.create.title') }}
    </p>

                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.settings.users.index.create.title') }}
    </p>
                            </template><template #content>
                                <!-- ID -->
                                <FormControl type="hidden" name="id" v-model="selectedEvents.id" />
                                <!-- Event Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.communications.events.index.create.name') }}
    </FormLabel>
                                    <FormControl type="text" name="name" rules="required" :value="$old('name')" v-model="selectedEvents.name" :label="$t('admin::app.marketing.communications.events.index.create.name')" :placeholder="$t('admin::app.marketing.communications.events.index.create.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Event Description -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.communications.events.index.create.description') }}
    </FormLabel>
                                    <FormControl type="textarea" class="h-25" id="description" name="description" rules="required" :value="$old('description')" v-model="selectedEvents.description" :label="$t('admin::app.marketing.communications.events.index.create.description')" />
                                    <FormError control-name="description" />
    </FormField>
                                <!-- Event Date -->
                                <FormField class="mb-0!">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.marketing.communications.events.index.create.date') }}
    </FormLabel>
                                    <FormControl type="date" class="cursor-pointer" name="date" rules="required" :value="$old('date')" v-model="selectedEvents.date" :label="$t('admin::app.marketing.communications.events.index.create.date')" :placeholder="$t('admin::app.marketing.communications.events.index.create.date')" />
                                    <FormError control-name="date" />
    </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.marketing.communications.events.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>

                    </form>
                </AdminForm>
</template>
