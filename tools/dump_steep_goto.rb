require_relative "steep_services"

GOTO_KINDS = %i[definition implementation type_definition].freeze

class GotoWithService
  def initialize(project, service, paths)
    paths.each do |path|
      target = project.target_for_inline_source_path(path) || project.target_for_source_path(path)
      service.typecheck_source(path: path, target: target) if target
    end
    @goto = Steep::Services::GotoService.new(type_check: service, assignment: Steep::Services::PathAssignment.all)
  end

  def locations(kind, path, line, column)
    @goto.public_send(kind, path: path, line: line, column: column).map { |location| SteepServices.location(location) }
  end
end

class GotoWithDatabase
  def initialize(project, service, paths)
    @project = project
    @paths = paths
    @provider = Steep::Server::InteractionProvider.new(service: service)
    @database = Steep::Server::TypeCheckDatabase.new
    paths.each do |path|
      target = project.target_for_inline_source_path(path) || project.target_for_source_path(path) or next
      typing = service.typecheck_source(path: path, target: target)&.typing or next
      entries = Steep::Server::TypeCheckDatabase.entries_from(typing)
      @database.update_source(path: project.absolute_path(path), target: target.name, diagnostics: [], entries: entries)
    end
    service.signature_services.each do |target_name, signature_service|
      Steep::Server::TypeCheckDatabase.rbs_entries_by_path(signature_service.latest_env).each do |path, entries|
        @database.update_rbs(path: project.absolute_path(path), target: target_name, entries: entries)
      end
    end
    @resolver = Steep::Server::GotoResolver.new(database: @database)
  end

  def locations(kind, path, line, column)
    from = @project.target_for_signature_path(path) ? :rbs : :ruby
    symbol = @provider.source_symbol(path: @project.absolute_path(path), line: line, column: column)
    @resolver.goto(kind: kind, from: from, result: symbol).map { |location| location_string(location) }
  end

  private

  def location_string(location)
    absolute_path = Steep::PathHelper.to_pathname(location[:uri])
    relative_path = @project.relative_path(absolute_path)
    path = @paths.include?(relative_path) ? relative_path : absolute_path
    range = location[:range]
    first = range[:start]
    last = range[:end]
    "#{path}:#{first[:line] + 1}:#{first[:character]}-#{last[:line] + 1}:#{last[:character]}"
  end
end

def locations(goto, kind, path, line, column)
  goto.locations(kind, path, line, column).sort
rescue => exception
  { "error" => exception.class.name }
end

goto_class = Gem::Version.new(Steep::VERSION) >= Gem::Version.new("2.2.0") ? GotoWithDatabase : GotoWithService

SteepServices.each_query(ARGV) do |project, service, paths, directory|
  goto = goto_class.new(project, service, paths)
  paths.each do |path|
    text = (project.base_dir + path).read
    SteepServices.query_positions(text).each do |line, column|
      result = GOTO_KINDS.to_h { |kind| [kind.to_s, locations(goto, kind, path, line, column)] }
      next if result.each_value.all? { |value| value.is_a?(Array) && value.empty? }

      SteepServices.print_result(directory, path, line, column, result)
    end
  end
end
