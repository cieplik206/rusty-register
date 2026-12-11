<!-- `v-downloadable-links`, ported from resources/views/admin/catalog/products/edit/types/downloadable.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $route } from '@admin/runtime'

export default defineComponent({
    name: 'VDownloadableLinks',
    props: ['errors'],

    data() {
        return {
            links: ($props().product?.downloadable_links),

            selectedLink: {},
        }
    },

    methods: {
        updateOrCreate(params) {
            if (this.selectedLink.id == undefined) {
                params.id = 'link_' + this.links.length;

                this.links.push(params);
            } else {
                const indexToUpdate = this.links.findIndex(link => link.id === params.id);

                this.links[indexToUpdate] = params;
            }

            this.resetForm();

            this.$refs.updateCreateLinkDrawer.close();
        },

        removeFile(type) {
            this.selectedLink[type] = '';
            this.selectedLink[type + '_name'] = '';
            this.selectedLink[type + '_url'] = '';

            if (this.$refs[type]) {
                this.$refs[type].value = '';
            }
        },

        uploadFile(type) {
            let self = this;

            let formData = new FormData();

            formData.append(type, this.$refs[type].files[0]);

            this.$axios.post(`${$route('admin.catalog.products.upload_link', $props().product?.id)}`, formData, {
                    headers: {
                        'Content-Type': 'multipart/form-data'
                    }
                })
                .then(function(response) {
                    Object.assign(self.selectedLink, response.data);
                })
                .catch(function() {});
        },

        remove(link) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    let index = this.links.indexOf(link);

                    this.links.splice(index, 1);
                }
            });
        },

        resetForm() {
            this.selectedLink = {
                title: '',
                type: 'file',
                file: '',
                file_name: '',
                file_url: '',
                url: '',
                sample_type: 'file',
                sample_file: '',
                sample_file_name: '',
                sample_file_url: '',
                sample_url: '',
                downloads: 1,
                sort_order: 0
            };
        },
    }
})
</script>

<template>
            <div class="box-shadow relative rounded-sm bg-white dark:bg-gray-900">
                <!-- Panel Header -->
                <div class="mb-2.5 flex justify-between gap-5 p-4">
                    <div class="flex flex-col gap-2">
                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.title') }}
    </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.info') }}
    </p>
                    </div>

                    <!-- Add Button -->
                    <div class="flex items-center gap-x-1">
                        <div
                            class="secondary-button"
                            @click="resetForm(); $refs.updateCreateLinkDrawer.open()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.add-btn') }}
    </div>
                    </div>
                </div>

                <!-- Panel Content -->
                <div
                    class="grid"
                    v-if="links.length"
                >
                    <!-- Draggable Products -->
                    <draggable
                        ghost-class="draggable-ghost"
                        handle=".icon-drag"
                        v-bind="{animation: 200}"
                        :list="links"
                        item-key="id"
                    >
                        <template #item="{ element, index }">
                            <div class="flex justify-between gap-2.5 border-b border-slate-300 p-4 dark:border-gray-800">
                                <!-- Hidden Input -->
                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + `][${$page.props.editLocale?.code}][title]`"
                                    :value="element.title"
                                />

                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + '][price]'"
                                    :value="element.price"
                                />

                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + '][downloads]'"
                                    :value="element.downloads"
                                />

                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + '][sort_order]'"
                                    :value="index"
                                />

                                <!-- File Hidden Fields -->
                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + '][type]'"
                                    :value="element.type"
                                />

                                <template v-if="element.type == 'file'">
                                    <input
                                        type="hidden"
                                        :name="'downloadable_links[' + element.id + '][file]'"
                                        :value="element.file"
                                    />

                                    <input
                                        type="hidden"
                                        :name="['downloadable_links[' + element.id + '][file_name]']"
                                        v-model="element.file_name"
                                    />
                                </template>

                                <template v-else>
                                    <input
                                        type="hidden"
                                        :name="['downloadable_links[' + element.id + '][url]']"
                                        v-model="element.url"
                                    />
                                </template>

                                <!-- Sample Hidden Fields -->
                                <input
                                    type="hidden"
                                    :name="'downloadable_links[' + element.id + '][sample_type]'"
                                    :value="element.sample_type"
                                />

                                <template v-if="element.sample_type == 'file'">
                                    <input
                                        type="hidden"
                                        :name="'downloadable_links[' + element.id + '][sample_file]'"
                                        :value="element.sample_file"
                                    />

                                    <input
                                        type="hidden"
                                        :name="['downloadable_links[' + element.id + '][sample_file_name]']"
                                        v-model="element.sample_file_name"
                                    />
                                </template>

                                <template v-else>
                                    <input
                                        type="hidden"
                                        :name="['downloadable_links[' + element.id + '][sample_url]']"
                                        v-model="element.sample_url"
                                    />
                                </template>

                                <!-- Information -->
                                <div class="flex gap-2.5">
                                    <!-- Drag Icon -->
                                    <i class="icon-drag cursor-grab text-xl text-gray-600 transition-all dark:text-gray-300"></i>

                                    <div class="grid place-content-start gap-1.5">
                                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                                            {{ element.title }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            <template v-if="element.type == 'file'">
                                                <div>
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.file') }}
                                                    <a
                                                        :href="element.file_url"
                                                        target="_blank"
                                                        class="break-all text-blue-600 transition-all hover:underline"
                                                    >
                                                        {{ element.file_name }}
                                                    </a>
                                                </div>
                                            </template>

                                            <template v-else>
                                                <div>
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.url') }}
                                                    <a
                                                        :href="element.url"
                                                        target="_blank"
                                                        class="break-all text-blue-600 transition-all hover:underline"
                                                    >
                                                        {{ element.url }}
                                                    </a>
                                                </div>
                                            </template>
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            <template v-if="element.sample_type == 'file'">
                                                <div v-if="element.sample_file_url">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.sample-file') }}
                                                    <a
                                                        :href="element.sample_file_url"
                                                        target="_blank"
                                                        class="break-all text-blue-600 transition-all hover:underline"
                                                    >
                                                        {{ element.sample_file_name }}
                                                    </a>
                                                </div>
                                            </template>

                                            <template v-else>
                                                <div v-if="element.sample_url">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.sample-url') }}
                                                    <a
                                                        :href="element.sample_url"
                                                        target="_blank"
                                                        class="break-all text-blue-600 transition-all hover:underline"
                                                    >
                                                        {{ element.sample_url }}
                                                    </a>
                                                </div>
                                            </template>
                                        </p>
                                    </div>
                                </div>

                                <!-- Actions -->
                                <div class="grid place-content-start gap-1 text-right">
                                    <p class="font-semibold text-gray-800 dark:text-white">
                                        {{ $admin.formatPrice(element.price) }}
                                    </p>

                                    <div class="flex items-center gap-x-5">
                                        <p
                                            class="cursor-pointer text-red-600 transition-all hover:underline"
                                            @click="remove(element)"
                                        >
                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.delete-btn') }}
    </p>

                                        <p
                                            class="cursor-pointer text-blue-600 transition-all hover:underline"
                                            @click="selectedLink = element; $refs.updateCreateLinkDrawer.open()"
                                        >
                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.edit-btn') }}
    </p>
                                    </div>
                                </div>
                            </div>
                        </template>
                    </draggable>
                </div>

                <!-- For Empty Links -->
                <div
                    class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                    v-else
                >
                    <!-- Placeholder Image -->
                    <img
                        :src="$asset('images/icon-add-product.svg')"
                        class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                    />

                    <!-- Add Variants Information -->
                    <div class="flex flex-col items-center gap-1.5">
                        <p class="text-base font-semibold text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.empty-title') }}
    </p>

                        <p class="text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.empty-info') }}
    </p>
                    </div>

                    <!-- Add Row Button -->
                    <div
                        class="secondary-button text-sm"
                        @click="resetForm(); $refs.updateCreateLinkDrawer.open()"
                    >
                        {{ $t('admin::app.catalog.products.edit.types.downloadable.links.add-btn') }}
    </div>
                </div>

                <!-- Add Option Form Modal -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form @submit="handleSubmit($event, updateOrCreate)">
                        <!-- Search Drawer -->
                        <Drawer ref="updateCreateLinkDrawer" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #header>
                                <div class="grid gap-3">
                                    <div class="flex items-center justify-between">
                                        <p class="text-xl font-medium dark:text-white">
                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.title') }}
    </p>

                                        <button class="primary-button ltr:mr-11 rtl:ml-11">
                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.save-btn') }}
    </button>
                                    </div>
                                </div>
                            </template><template #content>
                                <!-- Modal Content -->
                                <div class="px-4 py-2.5">
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.name') }}
    </FormLabel>
                                        <FormControl type="text" name="title" rules="required" v-model="selectedLink.title" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.name')" />
                                        <FormError control-name="title" />
    </FormField>
                                    <div class="flex gap-4">
                                        <FormField class="flex-1">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.price') }}
    </FormLabel>
                                            <FormControl type="text" name="price" rules="required|decimal|min_value:0" v-model="selectedLink.price" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.price')" />
                                            <FormError control-name="price" />
    </FormField>
                                        <FormField class="flex-1">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.downloads') }}
    </FormLabel>
                                            <FormControl type="text" name="downloads" rules="required|numeric|min_value:0" v-model="selectedLink.downloads" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.downloads')" />
                                            <FormError control-name="downloads" />
    </FormField>
    </div>

                                    <div class="flex gap-4">
                                        <FormField class="flex-1">
                                            <FormLabel class="required">
                                                {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file-type') }}
    </FormLabel>
                                            <FormControl type="select" name="type" rules="required" v-model="selectedLink.type" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file-type')">
                                                <option value="file">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file') }}
    </option>

                                                <option value="url">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url') }}
    </option>
                                            </FormControl>
                                            <FormError control-name="type" />
    </FormField>
                                        <!-- If Type is File -->
                                        <template v-if="selectedLink.type == 'file'">
                                            <FormField class="min-w-0 flex-1">
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file') }}
    </FormLabel>
                                                <FormControl type="hidden" name="file" rules="required" v-model="selectedLink.file" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file')" />
                                                <FormControl type="hidden" name="file_name" v-model="selectedLink.file_name" />
                                                <FormControl type="hidden" name="file_url" v-model="selectedLink.file_url" />
                                                <div class="flex items-center gap-2.5">
                                                    <label
                                                        class="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400"
                                                        :class="[errors['file'] ? 'border border-red-600 hover:border-red-600' : '']"
                                                    >
                                                        <span class="shrink-0 rounded-sm bg-gray-100 px-3 py-1.5 text-xs font-medium text-gray-700 dark:bg-gray-800 dark:text-gray-300">
                                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.choose-file') }}
    </span>

                                                        <span
                                                            class="min-w-0 truncate"
                                                            v-text="selectedLink.file_name"
                                                            v-if="selectedLink.file_name && ! selectedLink.file_url"
                                                        >
                                                        </span>

                                                        <input
                                                            type="file"
                                                            class="hidden"
                                                            name="file"
                                                            ref="file"
                                                            @change="uploadFile('file')"
                                                        />
                                                    </label>

                                                    <span
                                                        class="icon-delete shrink-0 cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                                                        v-if="selectedLink.file_name || selectedLink.file_url"
                                                        @click="removeFile('file')"
                                                    >
                                                    </span>
                                                </div>

                                                <a
                                                    :href="selectedLink.file_url"
                                                    class="break-all text-sm text-blue-600 transition-all hover:underline"
                                                    target="_blank"
                                                    v-if="selectedLink.file_url"
                                                >
                                                    {{ selectedLink.file_name }}
                                                </a>

                                                <FormError control-name="file" />
    </FormField>
    </template>

                                        <!-- Else URL -->
                                        <template v-else>
                                            <FormField class="flex-1">
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url') }}
    </FormLabel>
                                                <FormControl type="text" name="url" rules="required" v-model="selectedLink.url" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url')" />
                                                <FormError control-name="url" />
    </FormField>
    </template>
                                    </div>

                                    <div class="flex gap-4">
                                        <FormField class="flex-1">
                                            <FormLabel>
                                                {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.sample-type') }}
    </FormLabel>
                                            <FormControl type="select" name="sample_type" v-model="selectedLink.sample_type">
                                                <option value="file">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.file') }}
    </option>

                                                <option value="url">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url') }}
    </option>
                                            </FormControl>
    </FormField>
                                        <!-- If Type is File -->
                                        <template v-if="selectedLink.sample_type == 'file'">
                                            <FormField class="min-w-0 flex-1">
                                                <FormLabel>
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.sample') }}
    </FormLabel>
                                                <FormControl type="hidden" name="sample_file" v-model="selectedLink.sample_file" />
                                                <FormControl type="hidden" name="sample_file_name" v-model="selectedLink.sample_file_name" />
                                                <FormControl type="hidden" name="sample_file_url" v-model="selectedLink.sample_file_url" />
                                                <div class="flex items-center gap-2.5">
                                                    <label
                                                        class="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400"
                                                    >
                                                        <span class="shrink-0 rounded-sm bg-gray-100 px-3 py-1.5 text-xs font-medium text-gray-700 dark:bg-gray-800 dark:text-gray-300">
                                                            {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.choose-file') }}
    </span>

                                                        <span
                                                            class="min-w-0 truncate"
                                                            v-text="selectedLink.sample_file_name"
                                                            v-if="selectedLink.sample_file_name && ! selectedLink.sample_file_url"
                                                        >
                                                        </span>

                                                        <input
                                                            type="file"
                                                            class="hidden"
                                                            name="sample_file"
                                                            ref="sample_file"
                                                            @change="uploadFile('sample_file')"
                                                        />
                                                    </label>

                                                    <span
                                                        class="icon-delete shrink-0 cursor-pointer rounded-md p-1.5 text-2xl hover:bg-gray-200 dark:hover:bg-gray-800"
                                                        v-if="selectedLink.sample_file_name || selectedLink.sample_file_url"
                                                        @click="removeFile('sample_file')"
                                                    >
                                                    </span>
                                                </div>

                                                <a
                                                    :href="selectedLink.sample_file_url"
                                                    target="_blank"
                                                    class="break-all text-sm text-blue-600 transition-all hover:underline"
                                                    v-if="selectedLink.sample_file_url"
                                                >
                                                    {{ selectedLink.sample_file_name }}
                                                </a>
                                            </FormField>
    </template>

                                        <!-- Else URL -->
                                        <template v-else>
                                            <FormField class="flex-1">
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url') }}
    </FormLabel>
                                                <FormControl type="text" name="sample_url" rules="required" v-model="selectedLink.sample_url" :label="$t('admin::app.catalog.products.edit.types.downloadable.links.update-create.url')" />
                                                <FormError control-name="sample_url" />
    </FormField>
    </template>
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
