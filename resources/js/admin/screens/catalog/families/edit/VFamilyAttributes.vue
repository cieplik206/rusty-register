<!-- `v-family-attributes`, ported from resources/views/admin/catalog/families/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'

export default defineComponent({
    name: 'VFamilyAttributes',
    data: function () {
        return {
            selectedGroup: {
                id: null,
                code: null,
                name: null,
            },

            editableGroup: {
                id: null,
                code: null,
                name: null,
            },

            columnGroups: ($props().attributeFamily?.column_groups),

            customAttributes: ($props().customAttributes),

            dropReverted: false,
        }
    },

    created() {
        window.addEventListener('click', this.handleFocusOut);
    },

    computed: {
        unassignedAttributes() {
            this.columnGroups[1] = this.columnGroups[1] || [];
            this.columnGroups[2] = this.columnGroups[2] || [];

            return this.customAttributes.filter(attribute => {
                const isInGroup1 = this.columnGroups[1].some(group => 
                    group.custom_attributes.some(customAttribute => customAttribute.id === attribute.id)
                );

                const isInGroup2 = this.columnGroups[2].some(group => 
                    group.custom_attributes.some(customAttribute => customAttribute.id === attribute.id)
                );

                return !isInGroup1 && !isInGroup2;
            });
        },
    },

    methods: {
        onMove: function(e) {
            if (
                e.to.id === 'unassigned-attributes'
                && ! e.draggedContext.element.is_user_defined
            ) {
                this.dropReverted = true;

                return false;
            } else {
                this.dropReverted = false;
            }
        },

        onEnd: function(e) {
            if (this.dropReverted) {
                this.$emitter.emit('add-flash', { type: 'warning', message: `${$t('admin::app.catalog.families.create.removal-not-possible')}` });
            }
        },

        getGroupAttributes(group) {
            group.custom_attributes.forEach((attribute, index) => {
                attribute.group_id = group.id;
            });

            return group.custom_attributes;
        },

        groupSelected(group) {
            if (this.selectedGroup.id) {
                this.editableGroup = this.selectedGroup.id == group.id
                    ? group
                    : {
                        id: null,
                        code: null,
                        name: null,
                    };
            }

            this.selectedGroup = group;
        },

        addGroup(params, { resetForm, setErrors }) {
            let isGroupCodeAlreadyExists = this.isGroupCodeAlreadyExists(params.code);

            let isGroupNameAlreadyExists = this.isGroupNameAlreadyExists(params.name);

            if (isGroupCodeAlreadyExists || isGroupCodeAlreadyExists) {
                if (isGroupCodeAlreadyExists) {
                    setErrors({'code': [`${$t('admin::app.catalog.families.edit.group-code-already-exists')}`]});
                }

                if (isGroupNameAlreadyExists) {
                    setErrors({'name': [`${$t('admin::app.catalog.families.edit.group-name-already-exists')}`]});
                }

                return;
            }

            this.columnGroups[params.column].push({
                'id': 'group_' + params.column + '_' + this.columnGroups[params.column].length,
                'code': params.code,
                'name': params.name,
                'is_user_defined': 1,
                'custom_attributes': [],
            });

            resetForm();

            this.$refs.addGroupModal.close();
        },

        isGroupCodeAlreadyExists(code) {
            return this.columnGroups[1].find(group => group.code == code) || this.columnGroups[2].find(group => group.code == code);
        },

        isGroupNameAlreadyExists(name) {
            return this.columnGroups[1].find(group => group.name == name) || this.columnGroups[2].find(group => group.name == name);
        },

        isGroupContainsSystemAttributes(group) {
            return group.custom_attributes.find(attribute => ! attribute.is_user_defined);
        },

        deleteGroup() {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    if (! this.selectedGroup.id) {
                        this.$emitter.emit('add-flash', { type: 'warning', message: `${$t('admin::app.catalog.families.edit.select-group')}` });

                        return;
                    }

                    if (this.isGroupContainsSystemAttributes(this.selectedGroup)) {
                        this.$emitter.emit('add-flash', { type: 'warning', message: `${$t('admin::app.catalog.families.edit.group-contains-system-attributes')}` });

                        return;
                    }

                    for (const [key, groups] of Object.entries(this.columnGroups)) {
                        let index = groups.indexOf(this.selectedGroup);

                        if (index > -1) {
                            groups.splice(index, 1);
                        }
                    }
                }
            });
        },

        handleFocusOut(e) {
            if (! e.target.classList.contains('group_node')) {
                this.editableGroup = {
                    id: null,
                    code: null,
                    name: null,
                };
            }
        },
    }
})
</script>

<template>
                <div class="">
                    <!-- Panel Header -->
                    <div class="mb-2.5 flex flex-wrap justify-between gap-2.5 p-4">
                        <!-- Panel Header -->
                        <div class="flex flex-col gap-2">
                            <p class="text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.families.edit.groups') }}
    </p>

                            <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                                {{ $t('admin::app.catalog.families.edit.groups-info') }}
    </p>
                        </div>

                        <!-- Panel Content -->
                        <div class="flex items-center gap-x-1">
                            <!-- Delete Group Button -->
                            <div
                                class="transparent-button text-red-600"
                                @click="deleteGroup"
                            >
                                {{ $t('admin::app.catalog.families.edit.delete-group-btn') }}
    </div>

                            <!-- Add Group Button -->
                            <div
                                class="secondary-button"
                                @click="$refs.addGroupModal.open()"
                            >
                                {{ $t('admin::app.catalog.families.edit.add-group-btn') }}
    </div>
                        </div>
                    </div>

                    <!-- Panel Content -->
                    <div class="flex [&>*]:flex-1 gap-5 justify-between px-4">
                        <!-- Attributes Groups Container -->
                        <div v-for="(groups, column) in columnGroups">
                            <!-- Attributes Groups Header -->
                            <div class="mb-4 flex flex-col">
                                <p class="font-semibold leading-6 text-gray-600 dark:text-gray-300">
                                    {{
                                        column == 1
                                        ? ($t('admin::app.catalog.families.edit.main-column'))
                                        : ($t('admin::app.catalog.families.edit.right-column'))
                                    }}
                                </p>

                                <p class="text-xs font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.families.edit.edit-group-info') }}
    </p>
                            </div>

                            <!-- Draggable Attribute Groups -->
                            <draggable
                                class="h-[calc(100vh-285px)] overflow-auto border-gray-200 pb-4 ltr:border-r rtl:border-l"
                                ghost-class="draggable-ghost"
                                handle=".icon-drag"
                                v-bind="{animation: 200}"
                                :list="groups"
                                item-key="id"
                                group="groups"
                            >
                                <template #item="{ element, index }">
                                    <div class="">
                                        <!-- Group Container -->
                                        <div class="group flex items-center">
                                            <!-- Toggle -->
                                            <i
                                                class="icon-sort-down cursor-pointer rounded-md text-xl transition-all hover:bg-gray-100 group-hover:text-gray-800 dark:hover:bg-gray-950 dark:group-hover:text-white"
                                                @click="element.hide = ! element.hide"
                                            ></i>

                                            <!-- Group Name -->
                                            <div
                                                class="group_node group flex max-w-max gap-1.5 rounded-sm py-1.5 text-gray-600 transition-all dark:text-gray-300 ltr:pr-1.5 rtl:pl-1.5"
                                                :class="{'bg-blue-600 text-white group-hover:[&>*]:text-white': selectedGroup.id == element.id}"
                                                @click.stop="groupSelected(element)"
                                            >
                                                <i class="icon-drag cursor-grab text-xl text-inherit transition-all group-hover:text-gray-800 dark:group-hover:text-white"></i>

                                                <i
                                                    class="text-xl text-inherit transition-all group-hover:text-gray-800 dark:group-hover:text-white"
                                                    :class="[element.is_user_defined ? 'icon-folder' : 'icon-folder-block']"
                                                ></i>

                                                <span
                                                    class="font-regular text-sm text-inherit transition-all group-hover:text-gray-800 dark:group-hover:text-white"
                                                    v-show="editableGroup.id != element.id"
                                                >
                                                    {{ element.name }}
                                                </span>

                                                <input
                                                    type="hidden"
                                                    :name="'attribute_groups[' + element.id + '][code]'"
                                                    :value="element.code"
                                                />

                                                <input
                                                    type="text"
                                                    :name="'attribute_groups[' + element.id + '][name]'"
                                                    class="group_node text-sm text-gray-600! dark:text-gray-300"
                                                    v-model="element.name"
                                                    v-show="editableGroup.id == element.id"
                                                />

                                                <input
                                                    type="hidden"
                                                    :name="'attribute_groups[' + element.id + '][position]'"
                                                    :value="index + 1"
                                                />

                                                <input
                                                    type="hidden"
                                                    :name="'attribute_groups[' + element.id + '][column]'"
                                                    :value="column"
                                                />
                                            </div>
                                        </div>

                                        <!-- Group Attributes -->
                                        <draggable
                                            class="ltr:ml-11 rtl:mr-11"
                                            ghost-class="draggable-ghost"
                                            handle=".icon-drag"
                                            v-bind="{animation: 200}"
                                            :list="getGroupAttributes(element)"
                                            item-key="id"
                                            group="attributes"
                                            :move="onMove"
                                            @end="onEnd"
                                            v-show="! element.hide"
                                        >
                                            <template #item="{ element, index }">
                                                <div class="group flex max-w-max gap-1.5 rounded-sm py-1.5 text-gray-600 dark:text-gray-300 ltr:pr-1.5 rtl:pl-1.5">
                                                    <i class="icon-drag cursor-grab text-xl transition-all group-hover:text-gray-800 dark:group-hover:text-white"></i>

                                                    <i
                                                        class="text-xl transition-all group-hover:text-gray-800 dark:group-hover:text-white"
                                                        :class="[element.is_user_defined ? 'icon-attribute' : 'icon-attribute-block']"
                                                    ></i>

                                                    <span class="font-regular text-sm transition-all group-hover:text-gray-800 dark:group-hover:text-white max-xl:text-xs">
                                                        {{ element.admin_name }}
                                                    </span>

                                                    <input
                                                        type="hidden"
                                                        :name="'attribute_groups[' + element.group_id + '][custom_attributes][' + index + '][id]'"
                                                        class="text-sm text-gray-600 dark:text-gray-300"
                                                        v-model="element.id"
                                                    />

                                                    <input
                                                        type="hidden"
                                                        :name="'attribute_groups[' + element.group_id + '][custom_attributes][' + index + '][position]'"
                                                        class="text-sm text-gray-600 dark:text-gray-300"
                                                        :value="index + 1"
                                                    />
                                                </div>
                                            </template>
                                        </draggable>
                                    </div>
                                </template>
                            </draggable>
                        </div>

                        <!-- Unassigned Attributes Container -->
                        <div class="">
                            <!-- Unassigned Attributes Header -->
                            <div class="mb-4 flex flex-col">
                                <p class="font-semibold leading-6 text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.catalog.families.edit.unassigned-attributes') }}
    </p>

                                <p class="text-xs font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.families.edit.unassigned-attributes-info') }}
    </p>
                            </div>

                            <!-- Draggable Unassigned Attributes -->
                            <draggable
                                id="unassigned-attributes"
                                class="h-[calc(100vh-285px)] overflow-auto pb-4"
                                ghost-class="draggable-ghost"
                                handle=".icon-drag"
                                v-bind="{animation: 200}"
                                :list="unassignedAttributes"
                                item-key="id"
                                group="attributes"
                            >
                                <template #item="{ element }">
                                    <div class="group flex max-w-max gap-1.5 rounded-sm py-1.5 text-gray-600 dark:text-gray-300 ltr:pr-1.5 rtl:pl-1.5">
                                        <i class="icon-drag cursor-grab text-xl transition-all group-hover:text-gray-800 dark:group-hover:text-white"></i>

                                        <i class="icon-attribute text-xl transition-all group-hover:text-gray-800 dark:group-hover:text-white"></i>

                                        <span class="font-regular text-sm transition-all group-hover:text-gray-800 dark:group-hover:text-white max-xl:text-xs">
                                            {{ element.admin_name }}
                                        </span>
                                    </div>
                                </template>
                            </draggable>
                        </div>
                    </div>

                    <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                        <form @submit="handleSubmit($event, addGroup)">
                            <Dialog ref="addGroupModal"><template #header>
                                    <p class="text-lg font-bold text-gray-800 dark:text-white">
                                        {{ $t('admin::app.catalog.families.edit.add-group-title') }}
    </p>
                                </template><template #content>
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.families.edit.code') }}
    </FormLabel>
                                        <FormControl type="text" name="code" rules="required" :label="$t('admin::app.catalog.families.edit.code')" :placeholder="$t('admin::app.catalog.families.edit.code')" />
                                        <FormError control-name="code" />
    </FormField>
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.families.edit.name') }}
    </FormLabel>
                                        <FormControl type="text" name="name" rules="required" :label="$t('admin::app.catalog.families.edit.name')" :placeholder="$t('admin::app.catalog.families.edit.name')" />
                                        <FormError control-name="name" />
    </FormField>
                                    <FormField class="mb-4">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.families.edit.column') }}
    </FormLabel>
                                        <FormControl type="select" name="column" rules="required" :label="$t('admin::app.catalog.families.edit.column')">
                                            <!-- Default Option -->
                                            <option value="">
                                                {{ $t('admin::app.catalog.families.create.select-group') }}
    </option>

                                            <option value="1">
                                                {{ $t('admin::app.catalog.families.edit.main-column') }}
    </option>

                                            <option value="2">
                                                {{ $t('admin::app.catalog.families.edit.right-column') }}
    </option>
                                        </FormControl>
                                        <FormError control-name="column" />
    </FormField>
    </template><template #footer>
                                    <!-- Save Button -->
                                    <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.families.edit.add-group-btn')" />
    </template>
                                <!-- Modal Header -->

                                <!-- Modal Content -->

                                <!-- Modal Footer -->

                            </Dialog>
    </form>
                    </AdminForm>
    </div>
</template>
