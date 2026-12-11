<!-- `v-users`, ported from resources/views/admin/settings/users/index.html -->
<script>
import { defineComponent } from 'vue'
import { $authUser, $props, $route } from '@admin/runtime'
import VMediaImages from '../../../../components/internal/media/images/VMediaImages.vue'

export default defineComponent({
    name: 'VUsers',
    components: { VMediaImages },

    data() {
        return {
            isUpdating: false,

            roles: ($props().roles),

            data: {
                user: {},
                images: [],
            },

            isLoading: false,

            currentUserId: `${$authUser('admin')?.id}`,
        }
    },

    methods: {
        /**
         * Create the user, or update them when the form holds an id.
         */
        updateOrCreate(params, { setErrors }) {
            this.isLoading = true;

            let formData = new FormData(this.$refs.userCreateForm);

            if (params.id) {
                formData.append('_method', 'put');
            }

            this.$axios.post(params.id ? `${$route('admin.settings.users.update')}` : `${$route('admin.settings.users.store')}`, formData, {
                    headers: {
                        'Content-Type': 'multipart/form-data',
                    }
                })
                .then((response) => {
                    this.isLoading = false;

                    this.$refs.userUpdateOrCreateModal.close();

                    this.$refs.datagrid.get();

                    this.$emitter.emit('add-flash', { type: 'success', message: response.data.message });

                    this.resetForm();
                })
                .catch(error => {
                    this.isLoading = false;

                    if (error.response.status == 422) {
                        setErrors(error.response.data.errors);
                    }
                });
        },

        /**
         * Fetch the user and open the modal on them.
         */
        editModal(url) {
            this.isUpdating = true;

            this.$axios.get(url)
                .then((response) => {
                    this.data = {
                        ...response.data,
                            images: response.data.user.image_url
                            ? [{ id: 'image', url: response.data.user.image_url }]
                            : [],
                            user: {
                                ...response.data.user,
                                password:'',
                                password_confirmation:'',
                            },
                    };

                    this.$refs.modalForm.setValues(response.data.user);

                    this.$refs.userUpdateOrCreateModal.toggle();
                })
                .catch(error => this.$emitter.emit('add-flash', {
                    type: 'error', message: error.response.data.message
                }));
        },

        /**
         * Empty the user the modal is bound to.
         */
        resetForm() {
            this.isUpdating = false;

            this.data = {
                user: {},
                images: [],
            };
        },
    },
})
</script>

<template>
                <div class="flex items-center justify-between">
                    <p class="text-xl font-bold text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.users.index.title') }}
    </p>

                    <div class="flex items-center gap-x-2.5">
                        <template v-if="$can('settings.users.create')">
    <button
                                type="button"
                                class="primary-button"
                                @click="resetForm();$refs.userUpdateOrCreateModal.open()"
                            >
                                {{ $t('admin::app.settings.users.index.create.title') }}
    </button>
                        </template>
    </div>
                </div>

                <DataTable :src="$route('admin.settings.users.index')" ref="datagrid">

                    <template #header="{
                        isLoading,
                        available,
                        applied,
                        selectAll,
                        sort,
                        performAction
                    }">
                        <div
                            class="row datagrid-head datagrid-head-cards grid grid-rows-1"
                            :style="`grid-template-columns: repeat(${($truthy((($can('settings.users.edit') || $can('settings.users.delete')))) ? '6' : '5')}, minmax(150px, 1fr));`"
                        >
                            <div
                                class="flex cursor-pointer gap-2.5"
                                v-for="(columnGroup, index) in ['user_id', 'user_name', 'status', 'email', 'role_name']"
                            >
                                <p class="text-gray-600 dark:text-gray-300">
                                    <span class="[&>*]:after:content-['_/_']">
                                        <span
                                            class="after:content-['/'] last:after:content-['']"
                                            :class="{
                                                'text-gray-800 dark:text-white font-medium': applied.sort.column == columnGroup,
                                                'cursor-pointer hover:text-gray-800 dark:hover:text-white': available.columns.find(columnTemp => columnTemp.index === columnGroup)?.sortable,
                                            }"
                                            @click="
                                                available.columns.find(columnTemp => columnTemp.index === columnGroup)?.sortable ? sort(available.columns.find(columnTemp => columnTemp.index === columnGroup)): {}
                                            "
                                        >
                                            {{ available.columns.find(columnTemp => columnTemp.index === columnGroup)?.label }}
                                        </span>
                                    </span>

                                    <!-- Filter Arrow Icon -->
                                    <i
                                        class="align-text-bottom text-base text-gray-800 dark:text-white ltr:ml-1.5 rtl:mr-1.5"
                                        :class="[applied.sort.order === 'asc' ? 'icon-down-stat': 'icon-up-stat']"
                                        v-if="columnGroup.includes(applied.sort.column)"
                                    ></i>
                                </p>
                            </div>

                            <!-- Actions -->
                            <template v-if="$truthy((($can('settings.users.edit') || $can('settings.users.delete'))))">
    <p class="flex justify-end gap-2.5">
                                    {{ $t('admin::app.components.datagrid.table.actions') }}
    </p>
                            </template>
    </div>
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
                            <!-- Columns stay tabular on a desktop, but the rows card on a phone. -->
                            <Shimmer name="datagrid.table.body" :card="true" :columns="($truthy((($can('settings.users.edit') || $can('settings.users.delete')))) ? 6 : 5)" />
    </template>

                        <template v-else>
                            <div
                                v-for="record in available.records"
                                class="row datagrid-card grid items-center gap-2.5 border-b px-4 py-4 text-gray-600 transition-all hover:bg-gray-50 dark:border-gray-800 dark:text-gray-300 dark:hover:bg-gray-950"
                                :style="`grid-template-columns: repeat(${($truthy((($can('settings.users.edit') || $can('settings.users.delete')))) ? '6' : '5')}, minmax(150px, 1fr));`"
                            >
                                <!-- ID -->
                                <p :data-label="$t('admin::app.settings.users.index.datagrid.id')">{{ record.user_id }}</p>

                                <!-- User Profile -->
                                <p :data-label="$t('admin::app.settings.users.index.datagrid.name')">
                                    <div class="flex items-center gap-2.5">
                                        <div
                                            class="border-3 mr-2 inline-block h-9 w-9 overflow-hidden rounded-full border-gray-800 text-center align-middle"
                                            v-if="record.user_img"
                                        >
                                            <img
                                                class="h-9 w-9"
                                                :src="record.user_img"
                                                :alt="record.user_name"
                                            />
                                        </div>

                                        <div
                                            class="profile-info-icon"
                                            v-else
                                        >
                                            <button class="flex h-9 w-9 cursor-pointer items-center justify-center rounded-full bg-blue-400 text-sm font-semibold leading-6 text-white transition-all hover:bg-blue-500 focus:bg-blue-500">
                                                {{ record.user_name[0].toUpperCase() }}
                                            </button>
                                        </div>

                                        <div class="text-sm break-all">
                                            {{ record.user_name }}
                                        </div>
                                    </div>
                                </p>

                                <!-- Status -->
                                <p :data-label="$t('admin::app.settings.users.index.datagrid.status')">{{ record.status }}</p>

                                <!-- Email -->
                                <p
                                    class="wrap-break-word"
                                    :data-label="$t('admin::app.settings.users.index.datagrid.email')"
                                >{{ record.email }}</p>

                                <!-- Role -->
                                <p :data-label="$t('admin::app.settings.users.index.datagrid.role')">{{ record.role_name }}</p>

                                <!-- Actions -->
                                <div
                                    class="flex justify-end"
                                    data-label="actions"
                                >
                                    <a
                                        v-if="record.actions.find(action => action.index === 'edit')"
                                        @click="id=1; editModal(record.actions.find(action => action.index === 'edit')?.url)"
                                    >
                                        <span
                                            :class="record.actions.find(action => action.index === 'edit')?.icon"
                                            class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                        >
                                        </span>
                                    </a>

                                    <a
                                        v-if="record.actions.find(action => action.index === 'delete')"
                                        @click="performAction(record.actions.find(action => action.index === 'delete'))"
                                    >
                                        <span
                                            :class="record.actions.find(action => action.index === 'delete')?.icon"
                                            class="cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                        >
                                        </span>
                                    </a>
                                </div>
                            </div>
                        </template>
                    </template>
                </DataTable>
                <!-- Modal Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit, setFieldError }" as="div" ref="modalForm">
                    <form
                        @submit="handleSubmit($event, updateOrCreate)"
                        ref="userCreateForm"
                    >
                        <!-- User Create Modal -->
                        <Dialog ref="userUpdateOrCreateModal"><template #header>
                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-if="isUpdating"
                                >
                                    {{ $t('admin::app.settings.users.index.edit.title') }}
    </p>

                                <p
                                    class="text-lg font-bold text-gray-800 dark:text-white"
                                    v-else
                                >
                                    {{ $t('admin::app.settings.users.index.create.title') }}
    </p>

                            </template><template #content>
                                <!-- Name -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.users.index.create.name') }}
    </FormLabel>
                                    <FormControl type="hidden" name="id" v-model="data.user.id" />
                                    <FormControl type="text" id="name" name="name" rules="required" v-model="data.user.name" :label="$t('admin::app.settings.users.index.create.name')" :placeholder="$t('admin::app.settings.users.index.create.name')" />
                                    <FormError control-name="name" />
    </FormField>
                                <!-- Email -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.settings.users.index.create.email') }}
    </FormLabel>
                                    <FormControl type="email" id="email" name="email" rules="required|email" v-model="data.user.email" :label="$t('admin::app.settings.users.index.create.email')" placeholder="email@example.com" />
                                    <FormError control-name="email" />
    </FormField>
                                <div class="flex gap-4">
                                    <!-- Password -->
                                    <FormField class="mb-2.5 flex-1">
                                        <FormLabel>
                                            {{ $t('admin::app.settings.users.index.create.password') }}
    </FormLabel>
                                        <FormControl type="password" id="password" name="password" rules="min:6" v-model="data.user.password" :label="$t('admin::app.settings.users.index.create.password')" :placeholder="$t('admin::app.settings.users.index.create.password')" ref="password" />
                                        <FormError control-name="password" />
    </FormField>
                                    <!-- Confirm Password -->
                                    <FormField class="flex-1">
                                        <FormLabel>
                                            {{ $t('admin::app.settings.users.index.create.confirm-password') }}
    </FormLabel>
                                        <FormControl type="password" id="password_confirmation" name="password_confirmation" rules="confirmed:@password" v-model="data.user.password_confirmation" :label="$t('admin::app.settings.users.index.create.password')" :placeholder="$t('admin::app.settings.users.index.create.confirm-password')" />
                                        <FormError control-name="password_confirmation" />
    </FormField>
    </div>

                                <div class="flex gap-4">
                                    <!-- Role -->
                                    <FormField class="w-full flex-1">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.settings.users.index.create.role') }}
    </FormLabel>
                                        <v-field
                                            name="role_id"
                                            rules="required"
                                            :label="$t('admin::app.settings.users.index.create.role')"
                                            v-model="data.user.role_id"
                                        >
                                            <select
                                                name="role_id"
                                                class="flex min-h-9.75 w-full rounded-md border bg-white px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                                :class="[errors['options[sort]'] ? 'border border-red-600 hover:border-red-600' : '']"
                                                v-model="data.user.role_id"
                                            >
                                                <option
                                                    value=""
                                                    disabled
                                                >
                                                    {{ $t('admin::app.settings.taxes.categories.index.create.select') }}
    </option>

                                                <option
                                                    v-for="role in roles"
                                                    :value="role.id"
                                                    :text="role.name"
                                                >
                                                </option>
                                            </select>
                                        </v-field>

                                        <FormError control-name="role_id" />
    </FormField>
                                    <template v-if="currentUserId != data.user.id">
                                        <FormField class="mb-0! w-full flex-1">
                                            <FormLabel>
                                                {{ $t('admin::app.settings.users.index.create.status') }}
    </FormLabel>
                                            <div class="mt-2.5 w-full gap-2.5">
                                                <FormControl type="switch" name="status" :value="1" v-model="data.user.status" :label="$t('admin::app.settings.users.index.create.status')" :checked="data.user.status" />
                                                <FormError control-name="status" />
    </div>
                                        </FormField>
    </template>

                                    <template v-else>
                                        <input
                                            type="hidden"
                                            name="status"
                                            v-model="data.user.status"
                                        />
                                    </template>
                                </div>

                                <FormField>
                                    <div class="hidden">
                                        <MediaImages name="image" accepted-types=".jpeg,.jpg,.png,.gif" max-size="10000" :uploaded-images="data.images" />
    </div>

                                    <v-media-images
                                        name="image"
                                        accepted-types=".jpeg,.jpg,.png,.gif"
                                        max-size="10000"
                                        :uploaded-images='data.images'
                                        :errors="errors"
                                        :set-field-error="setFieldError"
                                    >
                                    </v-media-images>

                                    <p class="required my-3 text-sm text-gray-400">
                                        {{ $t('admin::app.settings.users.index.create.upload-image-info') }}
    </p>
                                </FormField>
    </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="submit" class="primary-button justify-center" :title="$t('admin::app.settings.users.index.create.save-btn')" :loading="isLoading" :disabled="isLoading" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
